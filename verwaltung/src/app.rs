//! Gemeinsamer Zustand: Kern hinter einer Sperre, Schreiber zur Ablage, Kopplung zum
//! Spielserver. [`App::mit`] ist der einzige Weg, den Kern zu ändern.
use crate::kern::{Aenderung, Kern};
use crate::konfig::Konfig;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

pub struct App {
    kern: Mutex<Kern>,
    schreiber: UnboundedSender<Vec<Aenderung>>,
    pub konfig: Konfig,
    pub quelle: Box<dyn crate::anmeldequelle::Anmeldequelle>,
    /// Leitung zum verbundenen Spielserver; `None`, solange keiner verbunden ist.
    pub spiel: Mutex<Option<UnboundedSender<Value>>>,
}

pub type Geteilt = Arc<App>;

impl App {
    pub fn neu(kern: Kern, schreiber: UnboundedSender<Vec<Aenderung>>, konfig: Konfig) -> Geteilt {
        let quelle = crate::anmeldequelle::waehlen(&konfig.koordinator_url);
        Arc::new(App { kern: Mutex::new(kern), schreiber, konfig, quelle, spiel: Mutex::new(None) })
    }

    /// Kern benutzen; Änderungen gehen danach an die Ablage.
    pub fn mit<R>(&self, f: impl FnOnce(&mut Kern) -> R) -> R {
        let mut k = self.kern.lock().unwrap_or_else(|e| e.into_inner());
        let r = f(&mut k);
        let aus = k.ausgang();
        if !aus.is_empty() {
            let _ = self.schreiber.send(aus);
        }
        r
    }

    /// Nachricht an den Spielserver; false, wenn keiner verbunden ist.
    pub fn an_spiel(&self, msg: Value) -> bool {
        let g = self.spiel.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref().is_some_and(|tx| tx.send(msg).is_ok())
    }

    /// Werte für den Spielserver in `server/einstellungen.json` schreiben (atomar).
    pub fn einstellungen_schreiben(&self) {
        let werte = self.mit(|k| k.einstellungen.fuer_spiel());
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
