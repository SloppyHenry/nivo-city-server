//! Zentrale Konten beim Koordinator (G1f). Der Dienst prüft dessen Ed25519-Tokens selbst:
//! Form `base64url(json).base64url(signatur)`, JSON `{sub, name, v, exp}`. Den öffentlichen
//! Schlüssel (`GET /schluessel`) und die globalen Sperren (`GET /sperren`) holt
//! [`schleife`] regelmäßig ab; neu gesperrte, verbundene Spieler werden getrennt.
use crate::app::Geteilt;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::RwLock;
use std::time::Duration;

/// Abstand zwischen zwei Abrufen der Sperrliste.
const TAKT: Duration = Duration::from_secs(60);
pub const GESPERRT: &str = "Dieses Konto ist gesperrt.";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Inhalt {
    pub sub: i64,
    pub name: String,
    pub v: i64,
    pub exp: i64,
}

/// Lokale Konto-ID eines zentralen Kontos (für Bann, Whitelist, Stummschaltung).
pub fn konto_id(sub: i64) -> String {
    format!("k{sub}")
}

pub struct Koordinator {
    pub url: String,
    schluessel: RwLock<Option<VerifyingKey>>,
    gesperrt: RwLock<HashSet<i64>>,
}

impl Koordinator {
    pub fn neu(url: &str) -> Koordinator {
        let url = url.trim_end_matches('/').to_string();
        Koordinator { url, schluessel: RwLock::default(), gesperrt: RwLock::default() }
    }

    /// Schlüssel als Base64url setzen; false bei unbrauchbarem Wert.
    pub fn schluessel_setzen(&self, b64: &str) -> bool {
        let roh: Option<[u8; 32]> = B64.decode(b64.trim()).ok().and_then(|b| b.try_into().ok());
        let Some(k) = roh.and_then(|r| VerifyingKey::from_bytes(&r).ok()) else {
            return false;
        };
        *self.schluessel.write().unwrap_or_else(|e| e.into_inner()) = Some(k);
        true
    }

    pub fn hat_schluessel(&self) -> bool {
        self.schluessel.read().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    /// Sperrliste ersetzen; liefert die neu hinzugekommenen IDs.
    pub fn sperren_setzen(&self, ids: HashSet<i64>) -> Vec<i64> {
        let mut g = self.gesperrt.write().unwrap_or_else(|e| e.into_inner());
        let neu = ids.difference(&g).copied().collect();
        *g = ids;
        neu
    }

    pub fn ist_gesperrt(&self, sub: i64) -> bool {
        self.gesperrt.read().unwrap_or_else(|e| e.into_inner()).contains(&sub)
    }

    /// Signatur, Ablauf und globale Sperre prüfen.
    pub fn pruefen(&self, token: &str, jetzt: i64) -> Result<Inhalt, String> {
        let k = (*self.schluessel.read().unwrap_or_else(|e| e.into_inner()))
            .ok_or("Koordinator nicht erreichbar, bitte später erneut versuchen.")?;
        let i = entschluesseln(&k, token).ok_or("Bitte neu anmelden")?;
        if i.exp <= jetzt {
            return Err("Anmeldung abgelaufen, bitte neu anmelden".into());
        }
        if self.ist_gesperrt(i.sub) {
            return Err(GESPERRT.into());
        }
        Ok(i)
    }

    async fn holen(&self, c: &reqwest::Client, pfad: &str) -> Option<Value> {
        let r = c.get(format!("{}{pfad}", self.url)).timeout(Duration::from_secs(10)).send().await.ok()?;
        r.error_for_status().ok()?.json().await.ok()
    }

    /// Schlüssel (falls noch keiner da ist) und Sperren abholen; liefert neu gesperrte IDs.
    pub async fn abgleichen(&self, c: &reqwest::Client) -> Vec<i64> {
        if !self.hat_schluessel() {
            let v = self.holen(c, "/schluessel").await.unwrap_or_default();
            if !self.schluessel_setzen(v["schluessel"].as_str().unwrap_or("")) {
                tracing::warn!(url = %self.url, "Koordinator: kein öffentlicher Schlüssel");
            }
        }
        let Some(v) = self.holen(c, "/sperren").await else {
            tracing::warn!(url = %self.url, "Koordinator: Sperrliste nicht abrufbar");
            return Vec::new();
        };
        let ids = v["gesperrt"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
        self.sperren_setzen(ids)
    }
}

fn entschluesseln(k: &VerifyingKey, token: &str) -> Option<Inhalt> {
    let (a, b) = token.split_once('.')?;
    let json = B64.decode(a).ok()?;
    let sig: [u8; 64] = B64.decode(b).ok()?.try_into().ok()?;
    k.verify(&json, &Signature::from_bytes(&sig)).ok()?;
    serde_json::from_slice(&json).ok()
}

/// Hintergrundjob: abgleichen und neu gesperrte Spieler vom Spielserver trennen.
pub async fn schleife(app: Geteilt) {
    let c = reqwest::Client::new();
    loop {
        if let Some(ko) = app.quelle.koordinator() {
            for sub in ko.abgleichen(&c).await {
                let konto = konto_id(sub);
                if app.mit(|k| k.online.contains_key(&konto)) {
                    app.an_spiel(json!({"typ": "trennen", "konto": konto, "grund": GESPERRT}));
                }
            }
        }
        tokio::time::sleep(TAKT).await;
    }
}

#[cfg(test)]
#[path = "koordinator_tests.rs"]
mod tests;
