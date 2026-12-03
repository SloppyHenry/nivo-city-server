//! Öffentliche Server melden sich jede Minute beim Listendienst; private nie.
use crate::app::Geteilt;
use serde_json::{json, Value};
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Die Meldung; `None`, wenn der Server privat ist oder nicht läuft.
pub fn meldung(app: &Geteilt) -> Option<(String, Value)> {
    app.mit(|k| {
        let e = &k.einstellungen;
        if !e.wahr("oeffentlich") || !k.messwerte.verbunden || e.text("oeffentliche_adresse").is_empty() {
            return None;
        }
        let m = json!({
            "name": e.text("name"), "beschreibung": e.text("beschreibung"),
            "adresse": e.text("oeffentliche_adresse"), "spieler": k.online.len(),
            "max": e.zahl("max_spieler"), "karte": k.messwerte.karte,
            "passwort": !e.text("beitritt_passwort").is_empty(), "version": VERSION,
        });
        Some((e.text("listendienst"), m))
    })
}

pub async fn schleife(app: Geteilt) {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().expect("HTTP-Client");
    loop {
        if let Some((ziel, m)) = meldung(&app) {
            let url = format!("{}/melden", ziel.trim_end_matches('/'));
            if let Err(e) = client.post(&url).json(&m).send().await.and_then(|r| r.error_for_status()) {
                tracing::warn!("Listendienst nicht erreicht: {e}");
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
