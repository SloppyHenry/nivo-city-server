//! Gemeinsamer Zustand einer Instanz: Kern hinter einer Sperre, Schreiber zur Ablage,
//! Kopplung zum Spielserver. [`App::mit`] ist der einzige Weg, den Kern zu ändern.
//! Der Kern ist nur ein Zwischenspeicher: [`App::abgleichen`] lädt neu, sobald eine andere
//! Instanz geschrieben hat, [`App::barriere`] wartet, bis alles gespeichert ist.
use crate::kern::Kern;
use crate::konfig::Konfig;
use crate::schreiber::{Auftrag, Sender};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc::UnboundedSender, oneshot};

pub struct App {
    kern: Mutex<Kern>,
    schreiber: Sender,
    pub konfig: Konfig,
    pub quelle: Box<dyn crate::anmeldequelle::Anmeldequelle>,
    /// Leitung zum Spielserver, wenn er mit dieser Instanz gekoppelt ist.
    pub spiel: Mutex<Option<UnboundedSender<Value>>>,
    /// Stand der Ablage, den der Kern kennt.
    pub stand: Arc<AtomicI64>,
    /// Diese Instanz hält die Leader-Lease (Hintergrundjobs).
    pub leiter: AtomicBool,
    pub anfragen: AtomicU64,
    /// Fernzugang (iroh), sobald gestartet.
    pub fern: std::sync::OnceLock<crate::fern::FernRef>,
}

pub type Geteilt = Arc<App>;

impl App {
    pub fn neu(kern: Kern, schreiber: Sender, stand: Arc<AtomicI64>, konfig: Konfig) -> Geteilt {
        let quelle = crate::anmeldequelle::waehlen(&konfig.koordinator_url);
        Arc::new(App {
            kern: Mutex::new(kern),
            schreiber,
            konfig,
            quelle,
            spiel: Mutex::new(None),
            stand,
            leiter: AtomicBool::new(false),
            anfragen: AtomicU64::new(0),
            fern: std::sync::OnceLock::new(),
        })
    }

    /// Kern benutzen; Änderungen gehen danach an die Ablage.
    pub fn mit<R>(&self, f: impl FnOnce(&mut Kern) -> R) -> R {
        let mut k = self.kern.lock().unwrap_or_else(|e| e.into_inner());
        let r = f(&mut k);
        let aus = k.ausgang();
        if !aus.is_empty() {
            let _ = self.schreiber.send(Auftrag::Schreiben(aus));
        }
        r
    }

    /// Wartet, bis alle bisherigen Änderungen gespeichert sind.
    pub async fn barriere(&self) {
        let (tx, rx) = oneshot::channel();
        if self.schreiber.send(Auftrag::Barriere(tx)).is_ok() {
            let _ = rx.await;
        }
    }

    /// Lädt den Kern neu, falls eine andere Instanz inzwischen geschrieben hat.
    pub async fn abgleichen(&self) {
        let (tx, rx) = oneshot::channel();
        if self.schreiber.send(Auftrag::Abgleich(tx)).is_err() {
            return;
        }
        if let Ok(Some((stand, (saetze, protokoll, chat)))) = rx.await {
            let mut k = self.kern.lock().unwrap_or_else(|e| e.into_inner());
            k.neu_laden(saetze, protokoll, chat);
            self.stand.store(stand, Ordering::SeqCst);
        }
    }

    /// Leader-Lease holen bzw. verlängern; merkt das Ergebnis in [`App::leiter`].
    pub async fn fuehren(&self, jetzt: i64) -> bool {
        let (tx, rx) = oneshot::channel();
        let instanz = self.konfig.instanz.clone();
        let a = Auftrag::Fuehren { name: "jobs", instanz, jetzt, dauer: 30, antwort: tx };
        let ok = self.schreiber.send(a).is_ok() && rx.await.unwrap_or(false);
        self.leiter.store(ok, Ordering::SeqCst);
        ok
    }

    pub fn ist_leiter(&self) -> bool {
        self.leiter.load(Ordering::SeqCst)
    }

    /// Ablage erreichbar (`/ready`).
    pub async fn bereit(&self) -> bool {
        let (tx, rx) = oneshot::channel();
        self.schreiber.send(Auftrag::Bereit(tx)).is_ok() && rx.await.unwrap_or(false)
    }

    /// Nachricht an den Spielserver. Ist er mit einer anderen Instanz gekoppelt, geht sie
    /// als Auftrag über die Ablage dorthin. false, wenn kein Spielserver gekoppelt ist.
    pub fn an_spiel(&self, msg: Value) -> bool {
        let g = self.spiel.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = g.as_ref() {
            return tx.send(msg).is_ok();
        }
        drop(g);
        self.mit(|k| {
            let woanders = k.kopplung_bei.is_some();
            if woanders {
                k.auftrag_ablegen(&crate::geheim::uuid_v4(), msg);
            }
            woanders
        })
    }

    /// Einstellungen für den Spielserver; mit zentralen Konten zusätzlich `koordinator`
    /// (URL für Anmeldung im Spiel) und `konten_ziel` (Ziel, für das das Token gelten muss).
    pub fn werte_fuer_spiel(&self) -> serde_json::Value {
        let (mut werte, adresse) =
            self.mit(|k| (k.einstellungen.fuer_spiel(), k.einstellungen.text("oeffentliche_adresse")));
        if let Some(ko) = self.quelle.koordinator() {
            let fern = crate::fern::SERVER_ID.get().map(|id| format!("nivo://join/{id}")).unwrap_or_default();
            let ziel = if adresse.trim().is_empty() { fern } else { adresse.trim().to_string() };
            werte["koordinator"] = serde_json::json!(ko.url);
            werte["konten_ziel"] = serde_json::json!(ziel);
        }
        werte
    }

    /// Werte für den Spielserver in `server/einstellungen.json` schreiben (atomar).
    pub fn einstellungen_schreiben(&self) {
        let werte = self.werte_fuer_spiel();
        let ordner = self.konfig.daten.join("server");
        let ziel = ordner.join("einstellungen.json");
        let tmp = ordner.join("einstellungen.json.tmp");
        let ok = std::fs::create_dir_all(&ordner).is_ok()
            && std::fs::write(&tmp, serde_json::to_string_pretty(&werte).unwrap_or_default()).is_ok()
            && std::fs::rename(&tmp, &ziel).is_ok();
        if !ok {
            tracing::warn!("{} nicht schreibbar", ziel.display());
        }
    }
}
