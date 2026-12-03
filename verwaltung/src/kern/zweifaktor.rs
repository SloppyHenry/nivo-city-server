//! TOTP für Verwalter (freiwillig) mit 10 Wiederherstellungs-Codes.
use super::verwalter::Verwalter;
use super::{Ergebnis, Fehler, Kern};
use crate::{geheim, regeln};
use totp_rs::{Algorithm, Secret, TOTP};

const AUSSTELLER: &str = "Neon Pixel City";

fn totp(geheimnis: &str, name: &str) -> Option<TOTP> {
    let bytes = Secret::Encoded(geheimnis.to_string()).to_bytes().ok()?;
    TOTP::new(Algorithm::SHA1, 6, 1, 30, bytes, Some(AUSSTELLER.into()), name.into()).ok()
}

/// Prüft einen TOTP-Code zur Zeit `jetzt` (± 30 s).
pub fn code_passt(geheimnis: &str, name: &str, code: &str, jetzt: i64) -> bool {
    totp(geheimnis, name).is_some_and(|t| t.check(code.trim(), jetzt.max(0) as u64))
}

impl Kern {
    /// Zweiten Faktor prüfen; Wiederherstellungs-Codes gelten einmal.
    pub(super) fn zweiter_faktor(&mut self, mut v: Verwalter, code: &str) -> Ergebnis<Verwalter> {
        if v.totp.is_empty() {
            return Ok(v);
        }
        if code.trim().is_empty() {
            return Err(Fehler::neu("code", "Bitte den Code aus der Authenticator-App eingeben."));
        }
        if code_passt(&v.totp, &v.name, code, crate::zeit::jetzt()) {
            return Ok(v);
        }
        let h = geheim::sha256_hex(&code.trim().to_lowercase());
        let pos = v.wiederherstellung.iter().position(|w| geheim::gleich(w, &h));
        let pos = pos.ok_or_else(|| Fehler::neu("code", "Code stimmt nicht."))?;
        v.wiederherstellung.remove(pos);
        Ok(v)
    }

    /// Neues Geheimnis vormerken; liefert (Geheimnis, otpauth-URL).
    pub fn totp_beginnen(&mut self, token: &str) -> Option<(String, String)> {
        let h = geheim::sha256_hex(token);
        let mut s = self.admin_sitzungen.get(&h)?.clone();
        let geheimnis = Secret::generate_secret().to_encoded().to_string();
        let url = totp(&geheimnis, &s.name)?.get_url();
        s.totp_neu = geheimnis.clone();
        self.admin_sitzung_merken(&h, s);
        Some((geheimnis, url))
    }

    /// Mit einem Code bestätigen; liefert die Wiederherstellungs-Codes (nur jetzt sichtbar).
    pub fn totp_bestaetigen(&mut self, token: &str, code: &str, jetzt: i64) -> Ergebnis<Vec<String>> {
        let s = self.admin_sitzungen.get(&geheim::sha256_hex(token)).cloned();
        let s = s.filter(|s| !s.totp_neu.is_empty()).ok_or_else(|| Fehler::neu("code", "Bitte neu beginnen."))?;
        if !code_passt(&s.totp_neu, &s.name, code, jetzt) {
            return Err(Fehler::neu("code", "Code stimmt nicht."));
        }
        let codes: Vec<String> = (0..10).map(|_| geheim::zufall_hex(5)).collect();
        let mut v = self.verwalter[&regeln::schluessel(&s.name)].clone();
        v.totp = s.totp_neu.clone();
        v.wiederherstellung = codes.iter().map(|c| geheim::sha256_hex(c)).collect();
        self.verwalter_merken(v);
        self.protokollieren("admin", &format!("{}: Zwei-Faktor eingerichtet", s.name), "", jetzt);
        Ok(codes)
    }

    /// Zwei-Faktor eines Verwalters abschalten (Betreiber für andere).
    pub fn totp_aus(&mut self, name: &str, von: &str, jetzt: i64) -> Ergebnis<()> {
        let id = regeln::schluessel(name);
        let mut v = self.verwalter.get(&id).cloned().ok_or_else(|| Fehler::neu("name", "Unbekannt"))?;
        v.totp.clear();
        v.wiederherstellung.clear();
        self.verwalter_merken(v);
        self.protokollieren("admin", &format!("{von}: Zwei-Faktor von {name} zurückgesetzt"), "", jetzt);
        Ok(())
    }
}
