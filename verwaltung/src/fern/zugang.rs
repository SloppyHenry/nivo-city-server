//! Server password and access tokens. The same file exists in the game
//! (`nivo-city/native/rust/src/fern/zugang.rs`): change both.
//!
//! Only the server checks. Stored are the Argon2id hash and the SHA-256 hashes of the
//! access tokens; if the password changes, all tokens expire. After 5 failed attempts per
//! peer (iroh node or IP) it is blocked for 10 minutes.
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub const FEHLVERSUCHE: u32 = 5;
pub const SPERRE: i64 = 600;
pub const TOKEN_GILT: i64 = 30 * 86400;
/// Failed attempts of all peers together per lockout window. Protects against guessing with
/// constantly new iroh keys (they cost nothing); tokens stay valid meanwhile.
pub const FEHLVERSUCHE_GESAMT: u32 = 30;
/// Maximum number of remembered tokens (the oldest are dropped).
const MAX_TOKEN: usize = 5000;

/// Der gespeicherte Teil.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Gespeichert {
    /// Argon2id in PHC format; empty = no password.
    #[serde(default)]
    pub hash: String,
    /// SHA-256 (hex) of the token → expiry.
    #[serde(default)]
    pub token: HashMap<String, i64>,
}

#[derive(Debug, Default)]
pub struct Zugang {
    pub daten: Gespeichert,
    /// Peer → (failed attempts, blocked until).
    fehl: HashMap<String, (u32, i64)>,
    /// All failed attempts together: (window until, count).
    gesamt: (i64, u32),
    /// Fast hashes (tests only).
    pub test: bool,
}

/// Result of a check.
#[derive(Debug, PartialEq)]
pub enum Ergebnis {
    /// Admitted; a new token if one was issued.
    Ok(Option<String>),
    /// Password required, but none was sent.
    Noetig,
    Falsch,
    Gesperrt(i64),
}

impl Ergebnis {
    /// Response for the access stream.
    pub fn antwort(&self) -> Value {
        match self {
            Ergebnis::Ok(t) => json!({"ok": true, "token": t.clone().unwrap_or_default()}),
            Ergebnis::Noetig => {
                json!({"ok": false, "grund": "passwort", "text": "Dieser Server braucht ein Passwort."})
            }
            Ergebnis::Falsch => json!({"ok": false, "grund": "falsch", "text": "Passwort falsch."}),
            Ergebnis::Gesperrt(s) => json!({"ok": false, "grund": "gesperrt",
                "text": format!("Zu viele Fehlversuche. Bitte in {} Minuten erneut versuchen.", (s + 59) / 60)}),
        }
    }
}

fn sha(t: &str) -> String {
    hex::encode(Sha256::digest(t.as_bytes()))
}

pub fn zufall_token() -> String {
    let mut b = [0u8; 24];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut b);
    hex::encode(b)
}

impl Zugang {
    pub fn neu(daten: Gespeichert) -> Zugang {
        Zugang { daten, ..Default::default() }
    }

    pub fn noetig(&self) -> bool {
        !self.daten.hash.is_empty()
    }

    /// Set the password (empty = off). All tokens expire.
    pub fn setzen(&mut self, passwort: &str) {
        self.daten.token.clear();
        self.daten.hash = if passwort.is_empty() {
            String::new()
        } else {
            let p = if self.test { Params::new(64, 1, 1, None) } else { Params::new(19 * 1024, 2, 1, None) };
            let a = Argon2::new(Algorithm::Argon2id, Version::V0x13, p.expect("Argon2-Parameter"));
            a.hash_password(passwort.as_bytes(), &SaltString::generate(&mut OsRng)).expect("Argon2").to_string()
        };
    }

    /// Discard all tokens ("kick everyone").
    pub fn token_verwerfen(&mut self) {
        self.daten.token.clear();
    }

    /// Checks an access request `{passwort, token}` from `wer` at time `t`.
    pub fn pruefen(&mut self, wer: &str, anfrage: &Value, t: i64) -> Ergebnis {
        if !self.noetig() {
            return Ergebnis::Ok(None);
        }
        self.daten.token.retain(|_, bis| *bis > t);
        if let Some((_, bis)) = self.fehl.get(wer).filter(|(n, bis)| *n >= FEHLVERSUCHE && *bis > t) {
            return Ergebnis::Gesperrt(bis - t);
        }
        let token = anfrage["token"].as_str().unwrap_or("");
        if !token.is_empty() && self.daten.token.contains_key(&sha(token)) {
            return Ergebnis::Ok(None);
        }
        if self.gesamt.0 > t && self.gesamt.1 >= FEHLVERSUCHE_GESAMT {
            return Ergebnis::Gesperrt(self.gesamt.0 - t);
        }
        let passwort = anfrage["passwort"].as_str().unwrap_or("");
        if passwort.is_empty() {
            return Ergebnis::Noetig;
        }
        let passt = PasswordHash::new(&self.daten.hash)
            .map(|h| Argon2::default().verify_password(passwort.as_bytes(), &h).is_ok())
            .unwrap_or(false);
        if !passt {
            self.fehler_merken(wer, t);
            return Ergebnis::Falsch;
        }
        self.fehl.remove(wer);
        let voll = self.daten.token.len() >= MAX_TOKEN;
        let aeltester = self.daten.token.iter().min_by_key(|(_, b)| **b).map(|(k, _)| k.clone());
        if let Some(k) = aeltester.filter(|_| voll) {
            self.daten.token.remove(&k);
        }
        let neu = zufall_token();
        self.daten.token.insert(sha(&neu), t + TOKEN_GILT);
        Ergebnis::Ok(Some(neu))
    }

    /// Count a failed attempt from `wer` (per peer and across all).
    fn fehler_merken(&mut self, wer: &str, t: i64) {
        let e = self.fehl.entry(wer.to_string()).or_insert((0, 0));
        if e.1 <= t && e.0 >= FEHLVERSUCHE {
            *e = (0, 0);
        }
        e.0 += 1;
        e.1 = t + SPERRE;
        if self.gesamt.0 <= t {
            self.gesamt = (t + SPERRE, 0);
        }
        self.gesamt.1 += 1;
    }

    /// Remove old failed attempt entries.
    pub fn aufraeumen(&mut self, t: i64) {
        self.fehl.retain(|_, (_, bis)| *bis > t);
        self.daten.token.retain(|_, bis| *bis > t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zugang(pw: &str) -> Zugang {
        let mut z = Zugang { test: true, ..Default::default() };
        z.setzen(pw);
        z
    }

    #[test]
    fn ohne_passwort_offen() {
        assert_eq!(zugang("").pruefen("a", &json!({}), 0), Ergebnis::Ok(None));
    }

    #[test]
    fn passwort_token_und_verfall() {
        let mut z = zugang("geheim");
        assert!(z.daten.hash.starts_with("$argon2id$"));
        assert_eq!(z.pruefen("a", &json!({}), 0), Ergebnis::Noetig);
        let Ergebnis::Ok(Some(token)) = z.pruefen("a", &json!({"passwort": "geheim"}), 0) else { panic!() };
        assert_eq!(z.pruefen("b", &json!({"token": token}), 10), Ergebnis::Ok(None));
        assert_eq!(z.pruefen("b", &json!({"token": token}), TOKEN_GILT + 1), Ergebnis::Noetig, "abgelaufen");
        let Ergebnis::Ok(Some(t2)) = z.pruefen("a", &json!({"passwort": "geheim"}), 0) else { panic!() };
        z.setzen("neu");
        assert_eq!(z.pruefen("a", &json!({"token": t2}), 1), Ergebnis::Noetig, "Änderung macht Token ungültig");
        assert!(!z.daten.token.values().any(|_| true));
    }

    #[test]
    fn sperre_ueber_alle_gegenstellen() {
        let mut z = zugang("geheim");
        let Ergebnis::Ok(Some(token)) = z.pruefen("freund", &json!({"passwort": "geheim"}), 0) else { panic!() };
        for i in 0..FEHLVERSUCHE_GESAMT {
            assert_eq!(z.pruefen(&format!("k{i}"), &json!({"passwort": "x"}), 1), Ergebnis::Falsch);
        }
        assert_eq!(z.pruefen("neu", &json!({"passwort": "geheim"}), 2), Ergebnis::Gesperrt(SPERRE - 1));
        assert_eq!(z.pruefen("freund", &json!({"token": token}), 2), Ergebnis::Ok(None), "Token gilt weiter");
        assert!(matches!(z.pruefen("neu", &json!({"passwort": "geheim"}), SPERRE + 2), Ergebnis::Ok(Some(_))));
    }

    #[test]
    fn sperre_nach_fehlversuchen() {
        let mut z = zugang("geheim");
        for _ in 0..FEHLVERSUCHE {
            assert_eq!(z.pruefen("a", &json!({"passwort": "x"}), 0), Ergebnis::Falsch);
        }
        assert_eq!(z.pruefen("a", &json!({"passwort": "geheim"}), 1), Ergebnis::Gesperrt(SPERRE - 1));
        assert!(
            matches!(z.pruefen("b", &json!({"passwort": "geheim"}), 1), Ergebnis::Ok(Some(_))),
            "andere Gegenstelle"
        );
        assert!(matches!(z.pruefen("a", &json!({"passwort": "geheim"}), SPERRE + 1), Ergebnis::Ok(Some(_))));
        assert_eq!(Ergebnis::Gesperrt(61).antwort()["grund"], "gesperrt");
    }
}
