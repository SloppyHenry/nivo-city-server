//! Passwort-Hashes: neu immer Argon2id (PHC-Text). Alte Einträge aus G1d
//! (PBKDF2-HMAC-SHA256 als `{verfahren, runden, salz, hash}`) werden nur geprüft.
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::Value;

/// Stärke: echte Werte oder schnelle für Tests.
#[derive(Clone, Copy)]
pub struct Staerke {
    pub speicher_kib: u32,
    pub runden: u32,
}

impl Staerke {
    pub const ECHT: Staerke = Staerke { speicher_kib: 19 * 1024, runden: 2 };
    pub const TEST: Staerke = Staerke { speicher_kib: 64, runden: 1 };
}

fn argon(s: Staerke) -> Argon2<'static> {
    let p = Params::new(s.speicher_kib, s.runden, 1, None).expect("Argon2-Parameter");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
}

/// Neuer Hash als JSON-Wert (Text im PHC-Format).
pub fn erzeugen(passwort: &str, s: Staerke) -> Value {
    let salz = SaltString::generate(&mut OsRng);
    let h = argon(s).hash_password(passwort.as_bytes(), &salz).expect("Argon2");
    Value::String(h.to_string())
}

/// true, wenn das Passwort zum Eintrag passt.
pub fn pruefen(passwort: &str, eintrag: &Value) -> bool {
    match eintrag {
        Value::String(phc) => PasswordHash::new(phc)
            .map(|h| Argon2::default().verify_password(passwort.as_bytes(), &h).is_ok())
            .unwrap_or(false),
        Value::Object(_) => pbkdf2_pruefen(passwort, eintrag),
        _ => false,
    }
}

/// true für alte Einträge, die beim nächsten Erfolg umgestellt werden.
pub fn veraltet(eintrag: &Value) -> bool {
    !eintrag.is_string()
}

fn pbkdf2_pruefen(passwort: &str, e: &Value) -> bool {
    let runden = e["runden"].as_u64().unwrap_or(0) as u32;
    let b64 = |k: &str| B64.decode(e[k].as_str().unwrap_or("")).unwrap_or_default();
    let (salz, soll) = (b64("salz"), b64("hash"));
    if runden == 0 || runden > 10_000_000 || salz.is_empty() || soll.is_empty() {
        return false;
    }
    let mut ist = vec![0u8; soll.len()];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(passwort.as_bytes(), &salz, runden, &mut ist);
    crate::geheim::gleich(&hex::encode(ist), &hex::encode(soll))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const VEKTOR: &str = "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783";

    #[test]
    fn argon_passt_und_falsch_nicht() {
        let h = erzeugen("geheim12345", Staerke::TEST);
        assert!(h.as_str().unwrap().starts_with("$argon2id$"));
        assert!(pruefen("geheim12345", &h));
        assert!(!pruefen("geheim12346", &h));
        assert!(!veraltet(&h));
    }

    #[test]
    fn pbkdf2_aus_g1d() {
        // RFC-7914-Testvektor: PBKDF2-HMAC-SHA256("passwd", "salt", 1, 64)
        let e = json!({"verfahren": "pbkdf2_sha256", "runden": 1, "salz": B64.encode("salt"),
            "hash": B64.encode(hex::decode(VEKTOR).unwrap())});
        assert!(pruefen("passwd", &e));
        assert!(!pruefen("passwx", &e));
        assert!(veraltet(&e));
    }
}
