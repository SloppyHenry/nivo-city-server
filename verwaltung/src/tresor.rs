//! Encryption of stored data (file storage, chats in MariaDB, list token).
//! AES-256-GCM with a separate sub-key per purpose, derived from `NPV_SCHLUESSEL`
//! via HKDF-SHA256. `NPV_SCHLUESSEL` itself still only encrypts the
//! SMTP password ([`crate::geheim::verschluesseln`]). Plain text without a marker counts as old
//! and is read so existing data can be re-encrypted at startup.
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::Aes256Gcm;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rand::RngCore;

/// Marker of encrypted files.
const DATEI: &[u8] = b"NPV-AES1";
/// Marker of encrypted text fields in the database.
const TEXT: &str = "e1:";

#[derive(Clone)]
pub struct Tresor {
    chiffre: Aes256Gcm,
}

impl Tresor {
    /// Sub-key for `zweck` (e.g. `ablage`, `chat`) from the main key.
    pub fn ableiten(haupt: &str, zweck: &str) -> Tresor {
        let mut key = [0u8; 32];
        hkdf::Hkdf::<sha2::Sha256>::new(Some(b"npv-tresor-v1"), haupt.as_bytes())
            .expand(zweck.as_bytes(), &mut key)
            .expect("32 Byte");
        Tresor { chiffre: Aes256Gcm::new(&key.into()) }
    }

    fn zu(&self, klar: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce);
        let mut out = nonce.to_vec();
        out.extend(self.chiffre.encrypt(&nonce.into(), klar).expect("AES"));
        out
    }

    fn auf(&self, daten: &[u8]) -> Result<Vec<u8>, String> {
        let (nonce, rest) = daten.split_at_checked(12).ok_or("zu kurz")?;
        let nonce: [u8; 12] = nonce.try_into().map_err(|_| "Nonce")?;
        self.chiffre.decrypt(&nonce.into(), rest).map_err(|_| "falscher Schlüssel oder beschädigt".into())
    }

    /// Encrypt the content of a file.
    pub fn datei_zu(&self, klar: &[u8]) -> Vec<u8> {
        [DATEI, &self.zu(klar)].concat()
    }

    /// Read file content; returns (plain text, was_encrypted).
    pub fn datei_auf(&self, daten: &[u8]) -> Result<(Vec<u8>, bool), String> {
        match daten.strip_prefix(DATEI) {
            Some(rest) => Ok((self.auf(rest)?, true)),
            None => Ok((daten.to_vec(), false)),
        }
    }

    /// Encrypt a text field (`e1:` + Base64).
    pub fn text_zu(&self, klar: &str) -> String {
        format!("{TEXT}{}", B64.encode(self.zu(klar.as_bytes())))
    }

    /// Read a text field; plain text without a marker (old) stays as it is.
    pub fn text_auf(&self, text: &str) -> Result<String, String> {
        let Some(rest) = text.strip_prefix(TEXT) else { return Ok(text.to_string()) };
        let daten = B64.decode(rest).map_err(|e| e.to_string())?;
        String::from_utf8(self.auf(&daten)?).map_err(|e| e.to_string())
    }

    pub fn ist_verschluesselt(text: &str) -> bool {
        text.starts_with(TEXT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rundlauf_und_alter_klartext() {
        let t = Tresor::ableiten(&"s".repeat(32), "chat");
        let z = t.text_zu("hallo welt");
        assert!(Tresor::ist_verschluesselt(&z) && !z.contains("hallo"));
        assert_eq!(t.text_auf(&z).unwrap(), "hallo welt");
        assert_eq!(t.text_auf("alt").unwrap(), "alt", "Klartext bleibt lesbar");
        let d = t.datei_zu(b"{\"a\":1}");
        assert_eq!(t.datei_auf(&d).unwrap(), (b"{\"a\":1}".to_vec(), true));
        assert_eq!(t.datei_auf(b"{}").unwrap(), (b"{}".to_vec(), false));
    }

    #[test]
    fn falscher_schluessel_und_anderer_zweck() {
        let t = Tresor::ableiten(&"s".repeat(32), "chat");
        let z = t.text_zu("geheim");
        assert!(Tresor::ableiten(&"x".repeat(32), "chat").text_auf(&z).is_err());
        assert!(Tresor::ableiten(&"s".repeat(32), "ablage").text_auf(&z).is_err(), "eigener Unterschlüssel");
    }
}
