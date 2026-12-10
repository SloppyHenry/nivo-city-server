//! Public servers report to the list service every minute; private ones never do.
use crate::app::Geteilt;
use serde_json::{json, Value};
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The report; `None` if the server is private or not running.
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
            "regeln": if e.wahr("whitelist") { vec!["whitelist"] } else { vec![] },
        });
        Some((e.text("listendienst"), m))
    })
}

/// Storage of the server token from the list service (proves that the address is ours).
fn token_datei(app: &Geteilt) -> std::path::PathBuf {
    app.konfig.daten.join("server").join("liste_token")
}

/// Report once if public; returns true on success.
pub async fn einmal(app: &Geteilt, client: &reqwest::Client) -> bool {
    let Some((ziel, mut m)) = meldung(app) else { return false };
    let datei = token_datei(app);
    let tresor = crate::tresor::Tresor::ableiten(&app.konfig.schluessel, "liste");
    let alt = std::fs::read_to_string(&datei).unwrap_or_default();
    m["token"] = json!(tresor.text_auf(alt.trim()).unwrap_or_default());
    crate::loeschauftraege::anhaengen(&mut m);
    let url = format!("{}/melden", ziel.trim_end_matches('/'));
    match client.post(&url).json(&m).send().await.and_then(|r| r.error_for_status()) {
        Ok(r) => {
            let antwort: Value = r.json().await.unwrap_or_default();
            crate::loeschauftraege::nach_meldung(app, &m, &antwort);
            if let Some(neu) = antwort["token"].as_str() {
                let _ = std::fs::create_dir_all(datei.parent().unwrap_or(&datei));
                if let Err(e) = std::fs::write(&datei, tresor.text_zu(neu)) {
                    tracing::warn!("Listen-Token nicht gespeichert: {e}");
                }
            }
            true
        }
        Err(e) => {
            tracing::warn!("Listendienst nicht erreicht: {e}");
            false
        }
    }
}

pub async fn schleife(app: Geteilt) {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().expect("HTTP-Client");
    loop {
        if app.ist_leiter() {
            app.abgleichen().await;
            einmal(&app, &client).await;
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
