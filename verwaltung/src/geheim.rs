//! Zufall, Hashes und Vergleiche in konstanter Zeit.
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// `n` Zufallsbytes als Hex.
pub fn zufall_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

/// Sechsstelliger Zifferncode.
pub fn zahlencode() -> String {
    format!("{:06}", rand::thread_rng().next_u32() % 1_000_000)
}

pub fn sha256_hex(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

/// Vergleich ohne Zeitverrat.
pub fn gleich(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Text mit AES-256-GCM verschlüsseln; Schlüssel = SHA-256 von `schluessel`.
pub fn verschluesseln(schluessel: &str, klar: &str) -> String {
    use aes_gcm::aead::{Aead, KeyInit};
    let key = Sha256::digest(schluessel.as_bytes());
    let c = aes_gcm::Aes256Gcm::new_from_slice(&key).expect("32 Byte");
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce);
    let daten = c.encrypt(&nonce.into(), klar.as_bytes()).expect("AES");
    format!("v1:{}:{}", hex::encode(nonce), hex::encode(daten))
}

/// Gegenstück zu [`verschluesseln`]; `None` bei falschem Schlüssel oder Format.
pub fn entschluesseln(schluessel: &str, text: &str) -> Option<String> {
    use aes_gcm::aead::{Aead, KeyInit};
    let mut teile = text.strip_prefix("v1:")?.split(':');
    let nonce: [u8; 12] = hex::decode(teile.next()?).ok()?.try_into().ok()?;
    let daten = hex::decode(teile.next()?).ok()?;
    let key = Sha256::digest(schluessel.as_bytes());
    let c = aes_gcm::Aes256Gcm::new_from_slice(&key).ok()?;
    String::from_utf8(c.decrypt(&nonce.into(), daten.as_slice()).ok()?).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn verschluesseln_rundlauf() {
        let v = super::verschluesseln("k".repeat(32).as_str(), "smtp-geheim");
        assert!(!v.contains("smtp-geheim"));
        assert_eq!(super::entschluesseln(&"k".repeat(32), &v).as_deref(), Some("smtp-geheim"));
        assert_eq!(super::entschluesseln(&"x".repeat(32), &v), None);
    }

    use super::*;

    #[test]
    fn zufall_ist_lang_und_verschieden() {
        let a = zufall_hex(32);
        assert_eq!(a.len(), 64);
        assert_ne!(a, zufall_hex(32));
        assert_eq!(zahlencode().len(), 6);
    }

    #[test]
    fn vergleich() {
        assert!(gleich("abc", "abc"));
        assert!(!gleich("abc", "abd"));
        assert!(!gleich("abc", "abcd"));
    }
}

/// Zufällige UUID v4 (stabile Konto-IDs, auch für die spätere zentrale Identität).
pub fn uuid_v4() -> String {
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex::encode(b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

#[cfg(test)]
mod uuid_tests {
    #[test]
    fn uuid_hat_form_und_version() {
        let u = super::uuid_v4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert_ne!(u, super::uuid_v4());
    }
}
