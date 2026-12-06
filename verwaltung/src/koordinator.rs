//! Central accounts at the coordinator. The service verifies its Ed25519 tokens itself:
//! format `base64url(json).base64url(signature)`, JSON `{sub, name, v, exp, aud}`. `aud` must
//! be exactly this server's `oeffentliche_adresse`. The public key (`GET /schluessel`)
//! and the global bans (`GET /sperren`) are fetched regularly by
//! [`schleife`]; newly banned connected players are disconnected.
use crate::app::Geteilt;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::RwLock;
use std::time::Duration;

/// Interval between two fetches of the ban list.
const TAKT: Duration = Duration::from_secs(60);
pub const GESPERRT: &str = "Dieses Konto ist gesperrt.";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Inhalt {
    pub sub: i64,
    pub name: String,
    pub v: i64,
    pub exp: i64,
    /// Target server (ws://… or wss://…) the token was issued for.
    #[serde(default)]
    pub aud: String,
}

/// Local account ID of a central account (for ban, whitelist, mute).
pub fn konto_id(sub: i64) -> String {
    format!("k{sub}")
}

pub struct Koordinator {
    pub url: String,
    schluessel: RwLock<Option<VerifyingKey>>,
    gesperrt: RwLock<HashSet<i64>>,
    /// Lowest valid account version per account: the highest seen so far or the one
    /// reported by the coordinator (`/sperren` → `versionen`, if it provides them).
    versionen: RwLock<HashMap<i64, i64>>,
}

impl Koordinator {
    pub fn neu(url: &str) -> Koordinator {
        let url = url.trim_end_matches('/').to_string();
        Koordinator { url, schluessel: RwLock::default(), gesperrt: RwLock::default(), versionen: RwLock::default() }
    }

    /// Set the key as Base64url; false for an unusable value.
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

    /// Replace the ban list; returns the newly added IDs.
    pub fn sperren_setzen(&self, ids: HashSet<i64>) -> Vec<i64> {
        let mut g = self.gesperrt.write().unwrap_or_else(|e| e.into_inner());
        let neu = ids.difference(&g).copied().collect();
        *g = ids;
        neu
    }

    pub fn ist_gesperrt(&self, sub: i64) -> bool {
        self.gesperrt.read().unwrap_or_else(|e| e.into_inner()).contains(&sub)
    }

    /// Take over minimum versions (only ever increase).
    pub fn versionen_setzen(&self, neu: impl IntoIterator<Item = (i64, i64)>) {
        let mut g = self.versionen.write().unwrap_or_else(|e| e.into_inner());
        for (sub, v) in neu {
            let min = g.entry(sub).or_insert(v);
            *min = (*min).max(v);
        }
    }

    /// Reject tokens with an older version than the known one; remember newer ones.
    fn version_pruefen(&self, sub: i64, v: i64) -> bool {
        let mut g = self.versionen.write().unwrap_or_else(|e| e.into_inner());
        let min = g.entry(sub).or_insert(v);
        if v < *min {
            return false;
        }
        *min = v;
        true
    }

    /// Check signature, expiry, target server, account version and global ban.
    /// `adresse` is our own `oeffentliche_adresse`; if empty, the server accepts nothing.
    pub fn pruefen(&self, token: &str, jetzt: i64, adresse: &str) -> Result<Inhalt, String> {
        let k = (*self.schluessel.read().unwrap_or_else(|e| e.into_inner()))
            .ok_or("Koordinator nicht erreichbar, bitte später erneut versuchen.")?;
        let i = entschluesseln(&k, token).ok_or("Bitte neu anmelden")?;
        if i.exp <= jetzt {
            return Err("Anmeldung abgelaufen, bitte neu anmelden".into());
        }
        if adresse.is_empty() || i.aud != adresse {
            return Err("Anmeldung gilt nicht für diesen Server, bitte neu anmelden".into());
        }
        if self.ist_gesperrt(i.sub) {
            return Err(GESPERRT.into());
        }
        if !self.version_pruefen(i.sub, i.v) {
            return Err("Anmeldung veraltet, bitte neu anmelden".into());
        }
        Ok(i)
    }

    async fn holen(&self, c: &reqwest::Client, pfad: &str) -> Option<Value> {
        let r = c.get(format!("{}{pfad}", self.url)).timeout(Duration::from_secs(10)).send().await.ok()?;
        r.error_for_status().ok()?.json().await.ok()
    }

    /// Fetch the key (if there is none yet) and the bans; returns newly banned IDs.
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
        let versionen = v["versionen"].as_object().into_iter().flatten();
        self.versionen_setzen(versionen.filter_map(|(k, v)| Some((k.parse().ok()?, v.as_i64()?))));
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

/// Background job: sync and disconnect newly banned players from the game server.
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
