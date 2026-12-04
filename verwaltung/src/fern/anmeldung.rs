//! Meldet den Server beim Koordinator an und erneuert alle 60 s (RELAY.md §5 Schritt 1):
//! Adressen, Relay, Name, Version, „Passwort nötig“, öffentlich, Verbindungsarten.
use super::melden::{adressen, aufruf, ERNEUERN};
use super::FernRef;
use crate::app::Geteilt;
use serde_json::{json, Value};
use std::time::Duration;

/// Felder der Meldung aus Einstellungen und Messwerten.
pub fn angaben(app: &Geteilt, fern: &FernRef) -> Value {
    let (direkt, relay) = fern.zaehlen();
    let mut v = app.mit(|k| {
        let e = &k.einstellungen;
        json!({
            "name": e.text("name"), "beschreibung": e.text("beschreibung"),
            "version": crate::liste_melden::VERSION, "oeffentlich": e.wahr("oeffentlich"),
            "spieler": k.online.len(), "max": e.zahl("max_spieler"), "karte": k.messwerte.karte,
        })
    });
    v["passwort"] = json!(fern.passwort_noetig());
    v["adressen"] = json!(adressen(&fern.endpoint.addr()));
    v["relay"] = json!(app.konfig.relay_url);
    v["direkt"] = json!(direkt);
    v["ueber_relay"] = json!(relay);
    v["relay_bytes"] = json!(fern.relay_bytes());
    v
}

/// Einmal melden; merkt Code und Status.
pub async fn einmal(app: &Geteilt, fern: &FernRef, client: &reqwest::Client) -> Result<String, String> {
    let r = aufruf(client, &app.konfig.vermittlung_url, &fern.schluessel, "anmelden", angaben(app, fern)).await;
    let mut status = fern.status.lock().unwrap_or_else(|e| e.into_inner());
    match r {
        Ok(v) => {
            let code = v["code"].as_str().unwrap_or("").to_string();
            *fern.code.lock().unwrap_or_else(|e| e.into_inner()) = code.clone();
            *status = "gemeldet".into();
            Ok(code)
        }
        Err(e) => {
            *status = e.clone();
            Err(e)
        }
    }
}

/// Neuen Code würfeln lassen; der alte wird sofort ungültig.
pub async fn code_neu(app: &Geteilt, fern: &FernRef) -> Result<String, String> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    let v = aufruf(&client, &app.konfig.vermittlung_url, &fern.schluessel, "code_neu", json!({})).await?;
    let code = v["code"].as_str().unwrap_or("").to_string();
    *fern.code.lock().unwrap_or_else(|e| e.into_inner()) = code.clone();
    Ok(code)
}

pub async fn schleife(app: Geteilt, fern: FernRef) {
    if app.konfig.vermittlung_url.is_empty() {
        *fern.status.lock().unwrap_or_else(|e| e.into_inner()) =
            "Koordinator abgeschaltet (NPV_VERMITTLUNG=aus)".into();
        return;
    }
    let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().expect("HTTP-Client");
    // Kurz warten, bis der Endpoint seine Adressen kennt.
    let _ = tokio::time::timeout(Duration::from_secs(5), fern.endpoint.online()).await;
    let mut gemeldet = false;
    loop {
        match einmal(&app, &fern, &client).await {
            Ok(code) if !gemeldet => {
                tracing::info!("Beim Koordinator angemeldet. Einladungscode: {code}");
                gemeldet = true;
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!("Koordinator: {e}");
                gemeldet = false;
            }
        }
        tokio::time::sleep(Duration::from_secs(ERNEUERN)).await;
    }
}
