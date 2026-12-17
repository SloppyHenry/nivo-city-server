//! Admin accounts with roles, setup of the first operator, sessions.
//! Two-factor authentication is in `zweifaktor.rs`.
use super::{Ergebnis, Fehler, Kern};
use crate::{geheim, passwort, regeln};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ART: &str = "verwalter";
pub const ART_SITZUNG: &str = "admin_sitzung";
/// A session's last-used time is stored at most this often.
const AUFFRISCHEN: i64 = 60;
/// A session ends after this much inactivity.
pub const UNTAETIG: i64 = 12 * 3600;
pub const ROLLEN: &[&str] = &["betreiber", "administrator", "moderator", "beobachter"];

/// Permissions; every role has all permissions of the roles below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Recht {
    Sehen = 0,
    Moderieren = 1,
    Verwalten = 2,
    Betreiben = 3,
}

pub fn rang(rolle: &str) -> Recht {
    match rolle {
        "betreiber" => Recht::Betreiben,
        "administrator" => Recht::Verwalten,
        "moderator" => Recht::Moderieren,
        _ => Recht::Sehen,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Verwalter {
    pub name: String,
    pub rolle: String,
    pub passwort: Value,
    /// Must change the password at the next login.
    pub wechsel: bool,
    pub totp: String,
    pub wiederherstellung: Vec<String>,
    pub gesperrt: bool,
    pub angelegt: i64,
    pub zuletzt: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminSitzung {
    pub name: String,
    pub csrf: String,
    pub letzte: i64,
    /// Secret reserved for the two-factor setup.
    pub totp_neu: String,
}

/// View for the UI (without hash and secrets).
#[derive(Debug, Clone, Serialize)]
pub struct VerwalterSicht {
    pub name: String,
    pub rolle: String,
    pub zweifaktor: bool,
    pub gesperrt: bool,
    pub wechsel: bool,
    pub angelegt: i64,
    pub zuletzt: i64,
}

impl From<&Verwalter> for VerwalterSicht {
    fn from(v: &Verwalter) -> Self {
        VerwalterSicht {
            name: v.name.clone(),
            rolle: v.rolle.clone(),
            zweifaktor: !v.totp.is_empty(),
            gesperrt: v.gesperrt,
            wechsel: v.wechsel,
            angelegt: v.angelegt,
            zuletzt: v.zuletzt,
        }
    }
}

impl Kern {
    /// Create the first operator account; only possible while there are no admins.
    pub fn einrichten(&mut self, name: &str, pw: &str, jetzt: i64) -> Ergebnis<()> {
        if !self.verwalter.is_empty() {
            return Err(Fehler::neu("nick", "Der Server ist schon eingerichtet."));
        }
        self.verwalter_neu(name, "betreiber", pw, false, jetzt)?;
        self.protokollieren("admin", &format!("Erster Betreiber {name} eingerichtet"), "", jetzt);
        Ok(())
    }

    /// First operator from the environment (NPV_ADMIN_NAME/NPV_ADMIN_PASSWORT): the operator
    /// chose the password, so the minimum length does not apply. Does nothing once admins exist.
    pub fn einrichten_vorgegeben(&mut self, name: &str, pw: &str, jetzt: i64) -> Ergebnis<bool> {
        if !self.verwalter.is_empty() {
            return Ok(false);
        }
        regeln::nick(name.trim()).map_or(Ok(()), |f| Err(Fehler::from(f)))?;
        if pw.is_empty() {
            return Err(Fehler::neu("passwort", "Leeres Passwort."));
        }
        let v = Verwalter {
            name: name.trim().into(),
            rolle: "betreiber".into(),
            passwort: passwort::erzeugen(pw, self.staerke()),
            angelegt: jetzt,
            ..Verwalter::default()
        };
        self.verwalter_merken(v);
        self.protokollieren("admin", &format!("Erster Betreiber {} vorgegeben", name.trim()), "", jetzt);
        Ok(true)
    }

    pub(super) fn verwalter_neu(
        &mut self,
        name: &str,
        rolle: &str,
        pw: &str,
        wechsel: bool,
        jetzt: i64,
    ) -> Ergebnis<()> {
        let name = name.trim();
        regeln::nick(name).map_or(Ok(()), |f| Err(Fehler::from(f)))?;
        regeln::passwort(pw).map_or(Ok(()), |f| Err(Fehler::from(f)))?;
        if self.verwalter.contains_key(&regeln::schluessel(name)) {
            return Err(Fehler::neu("nick", "Diesen Verwalter gibt es schon."));
        }
        if !ROLLEN.contains(&rolle) {
            return Err(Fehler::neu("rolle", "Unbekannte Rolle."));
        }
        let v = Verwalter {
            name: name.into(),
            rolle: rolle.into(),
            passwort: passwort::erzeugen(pw, self.staerke()),
            wechsel,
            angelegt: jetzt,
            ..Verwalter::default()
        };
        self.verwalter_merken(v);
        Ok(())
    }

    pub(super) fn verwalter_merken(&mut self, v: Verwalter) {
        let id = regeln::schluessel(&v.name);
        self.merken(ART, &id, &v);
        self.verwalter.insert(id, v);
    }

    /// Log in with password and (if set up) code; returns (token, session).
    pub fn admin_anmelden(
        &mut self,
        name: &str,
        pw: &str,
        code: &str,
        adresse: &str,
        jetzt: i64,
    ) -> Ergebnis<(String, AdminSitzung)> {
        let id = regeln::schluessel(name);
        let schluessel = [format!("v:{id}"), format!("vip:{adresse}")];
        let warten = schluessel.iter().map(|s| self.bremse.warten(s, jetzt)).max().unwrap_or(0);
        if warten > 0 {
            return Err(Fehler::neu("passwort", format!("Zu viele Fehlversuche. Bitte {warten} s warten.")));
        }
        let v = self.verwalter.get(&id).filter(|v| passwort::pruefen(pw, &v.passwort) && !v.gesperrt).cloned();
        let v = match v.map(|v| self.zweiter_faktor(v, code)) {
            Some(Ok(v)) => v,
            Some(Err(f)) if code.is_empty() => return Err(f),
            _ => {
                schluessel.iter().for_each(|s| self.bremse.fehler(s, jetzt));
                self.protokollieren(
                    "fehlversuch",
                    &format!("Verwaltung: Anmeldung {} fehlgeschlagen ({adresse})", regeln::reiner_text(name, 40)),
                    "",
                    jetzt,
                );
                return Err(Fehler::neu("passwort", "Name, Passwort oder Code stimmt nicht."));
            }
        };
        schluessel.iter().for_each(|s| self.bremse.erfolg(s));
        let mut v = v;
        v.zuletzt = jetzt;
        if passwort::veraltet(&v.passwort) {
            v.passwort = passwort::erzeugen(pw, self.staerke());
        }
        let name = v.name.clone();
        self.verwalter_merken(v);
        self.protokollieren("anmeldung", &format!("Verwaltung: {name} angemeldet"), "", jetzt);
        let token = geheim::zufall_hex(32);
        let s = AdminSitzung { name, csrf: geheim::zufall_hex(16), letzte: jetzt, totp_neu: String::new() };
        self.admin_sitzung_merken(&geheim::sha256_hex(&token), s.clone());
        Ok((token, s))
    }

    /// Valid session for the cookie token; refreshes the time.
    pub fn admin_sitzung(&mut self, token: &str, jetzt: i64) -> Option<(AdminSitzung, Verwalter)> {
        let h = geheim::sha256_hex(token);
        let s = self.admin_sitzungen.get_mut(&h)?;
        let v = self.verwalter.get(&regeln::schluessel(&s.name)).filter(|v| !v.gesperrt).cloned();
        if jetzt - s.letzte > UNTAETIG || v.is_none() {
            self.admin_abmelden(token);
            return None;
        }
        let alt = s.letzte;
        s.letzte = jetzt;
        let s = s.clone();
        if jetzt - alt >= AUFFRISCHEN {
            self.admin_sitzung_merken(&h, s.clone());
        }
        Some((s, v?))
    }

    /// Session (under the hash of its token) in memory and in storage.
    pub fn admin_sitzung_merken(&mut self, hash: &str, s: AdminSitzung) {
        self.merken(ART_SITZUNG, hash, &s);
        self.admin_sitzungen.insert(hash.to_string(), s);
    }

    /// End all sessions of the admin with key `id`.
    pub fn admin_sitzungen_entfernen(&mut self, id: &str) {
        let weg: Vec<String> = self
            .admin_sitzungen
            .iter()
            .filter(|(_, s)| regeln::schluessel(&s.name) == id)
            .map(|(h, _)| h.clone())
            .collect();
        for h in weg {
            self.admin_sitzungen.remove(&h);
            self.vergessen(ART_SITZUNG, &h);
        }
    }

    pub fn admin_abmelden(&mut self, token: &str) {
        let h = geheim::sha256_hex(token);
        self.admin_sitzungen.remove(&h);
        self.vergessen(ART_SITZUNG, &h);
    }
}
