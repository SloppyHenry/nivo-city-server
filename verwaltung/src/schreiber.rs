//! Der einzige Zugriff auf die Ablage: schreibt die Änderungen des Kerns der Reihe nach,
//! beantwortet Barrieren (alles Vorherige ist gespeichert), Abgleiche (hat eine andere
//! Instanz geschrieben?) und die Leader-Lease. So bleiben Instanzen zustandslos.
use crate::ablage::{Ablage, Bestand};
use crate::kern::Aenderung;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

pub enum Auftrag {
    Schreiben(Vec<Aenderung>),
    Barriere(oneshot::Sender<()>),
    /// Neuer Bestand, falls die Ablage weiter ist als der eigene Stand.
    Abgleich(oneshot::Sender<Option<(i64, Bestand)>>),
    Fuehren {
        name: &'static str,
        instanz: String,
        jetzt: i64,
        dauer: i64,
        antwort: oneshot::Sender<bool>,
    },
    Bereit(oneshot::Sender<bool>),
}

pub type Sender = mpsc::UnboundedSender<Auftrag>;

/// Startet den Schreiber; `stand` ist der Stand, den der Kern dieser Instanz kennt.
pub fn starten(mut ablage: Ablage, stand: Arc<AtomicI64>) -> Sender {
    let (tx, mut rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(a) = rx.recv().await {
            bearbeiten(&mut ablage, &stand, a).await;
        }
    });
    tx
}

async fn bearbeiten(ablage: &mut Ablage, stand: &AtomicI64, a: Auftrag) {
    match a {
        Auftrag::Schreiben(aenderungen) => match ablage.schreiben(aenderungen).await {
            // Nur der eigene Schreibvorgang dazwischen: Kern ist aktuell.
            Ok(neu) if neu == stand.load(Ordering::SeqCst) + 1 => stand.store(neu, Ordering::SeqCst),
            Ok(_) => {}
            Err(e) => tracing::error!("Ablage: {e}"),
        },
        Auftrag::Barriere(antwort) => {
            let _ = antwort.send(());
        }
        Auftrag::Abgleich(antwort) => {
            let _ = antwort.send(abgleich(ablage, stand.load(Ordering::SeqCst)).await);
        }
        Auftrag::Fuehren { name, instanz, jetzt, dauer, antwort } => {
            let ok = ablage.fuehren(name, &instanz, jetzt, dauer).await.unwrap_or_else(|e| {
                tracing::warn!("Leader-Lease: {e}");
                false
            });
            let _ = antwort.send(ok);
        }
        Auftrag::Bereit(antwort) => {
            let _ = antwort.send(ablage.bereit().await);
        }
    }
}

async fn abgleich(ablage: &mut Ablage, eigener: i64) -> Option<(i64, Bestand)> {
    let aktuell = ablage.stand().await.ok()?;
    if aktuell <= eigener {
        return None;
    }
    match ablage.laden().await {
        Ok(b) => Some((aktuell, b)),
        Err(e) => {
            tracing::error!("Abgleich: {e}");
            None
        }
    }
}
