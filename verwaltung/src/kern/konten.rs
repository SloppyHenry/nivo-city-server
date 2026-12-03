//! Spielerkonten: registrieren, anmelden, Sitzungen, Codes für Bestätigung und
//! neues Passwort. Verwaltungsaktionen stehen in `konten_admin.rs`.
use super::{Ergebnis, Fehler, Kern};
use crate::{geheim, passwort, regeln};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ART: &str = "konto";
pub const ART_SITZUNG: &str = "sitzung";
pub const ART_CODE: &str = "code";
pub const PREFIX: &str = "konto_";
const LANG: i64 = 30 * 24 * 3600;
const KURZ: i64 = 12 * 3600;
const MAX_SITZUNGEN: usize = 10;
pub const CODE_SEKUNDEN: i64 = 30 * 60;
const CODE_VERSUCHE: u32 = 5;
pub const FALSCH: &str = "Kennung oder Passwort stimmt nicht.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sperre {
    /// Ende; `None` = dauerhaft.
    pub bis: Option<i64>,
    pub grund: String,
    /// `sperre` oder `bann`.
    pub art: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Konto {
    pub id: String,
    pub nick: String,
    pub email: String,
    pub bestaetigt: bool,
    pub passwort: Value,
    pub angelegt: i64,
    pub zuletzt: i64,
    pub sperre: Option<Sperre>,
    pub stumm_bis: i64,
    pub whitelist: bool,
}

impl Konto {
    /// Gilt die Sperre zur Zeit `jetzt`?
    pub fn gesperrt(&self, jetzt: i64) -> Option<&Sperre> {
        self.sperre.as_ref().filter(|s| s.bis.is_none_or(|b| b > jetzt))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sitzung {
    pub konto: String,
    pub ablauf: i64,
    pub seit: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Code {
    pub hash: String,
    pub ablauf: i64,
    pub versuche: u32,
}

/// Antwort auf Anmeldung und Registrierung.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Angemeldet {
    pub konto: String,
    pub nick: String,
    pub sitzung: String,
    pub ablauf: i64,
    pub bestaetigt: bool,
}

/// Code für eine Mail: Empfänger, Nick, Code.
pub type MailCode = (String, String, String);

impl Kern {
    pub fn konto_zu(&self, kennung: &str) -> Option<&Konto> {
        let k = regeln::schluessel(kennung);
        self.konten.values().find(|a| regeln::schluessel(&a.nick) == k || a.email == k)
    }

    /// Neues Konto; `einladung` nur bei Registrierung per Einladung nötig.
    pub fn registrieren(
        &mut self,
        nick: &str,
        email: &str,
        pw: &str,
        einladung: &str,
        bleiben: bool,
        jetzt: i64,
    ) -> Ergebnis<(Angemeldet, Option<MailCode>)> {
        if let Some(f) = regeln::nick(nick).or(regeln::email(email)).or(regeln::passwort(pw)) {
            return Err(f.into());
        }
        let (nick, email) = (nick.trim().to_string(), regeln::schluessel(email));
        if self.konto_zu(&nick).is_some() {
            return Err(Fehler::neu("nick", "Dieser Nickname ist schon vergeben."));
        }
        if self.konto_zu(&email).is_some() {
            return Err(Fehler::neu("email", "Diese E-Mail-Adresse ist schon registriert."));
        }
        if self.einstellungen.text("registrierung") == "einladung" {
            self.einladung_einloesen(einladung, &nick, jetzt)?;
        }
        let id = format!("{PREFIX}{}", geheim::zufall_hex(8));
        let hash = passwort::erzeugen(pw, self.staerke());
        let konto =
            Konto { id: id.clone(), nick, email, passwort: hash, angelegt: jetzt, zuletzt: jetzt, ..Konto::default() };
        self.konto_merken(konto);
        self.protokollieren("anmeldung", &format!("Registriert: {}", self.konten[&id].nick), &id, jetzt);
        let mail = self.mail_moeglich().then(|| self.code_erzeugen("bestaetigung", &id, jetzt));
        Ok((self.sitzung_oeffnen(&id, bleiben, jetzt), mail.flatten()))
    }

    pub fn anmelden(
        &mut self,
        kennung: &str,
        pw: &str,
        bleiben: bool,
        adresse: &str,
        jetzt: i64,
    ) -> Ergebnis<Angemeldet> {
        let konto = self.konto_zu(kennung).cloned();
        let schluessel = konto.as_ref().map_or(format!("?{}", regeln::schluessel(kennung)), |k| k.id.clone());
        let ip = format!("ip:{adresse}");
        let warten = self.bremse.warten(&schluessel, jetzt).max(self.bremse.warten(&ip, jetzt));
        if warten > 0 {
            return Err(Fehler::neu("passwort", format!("Zu viele Fehlversuche. Bitte {warten} s warten.")));
        }
        let Some(mut konto) = konto.filter(|k| passwort::pruefen(pw, &k.passwort)) else {
            self.bremse.fehler(&schluessel, jetzt);
            self.bremse.fehler(&ip, jetzt);
            self.protokollieren("fehlversuch", &format!("Anmeldung fehlgeschlagen ({adresse})"), "", jetzt);
            return Err(Fehler::neu("passwort", FALSCH));
        };
        self.bremse.erfolg(&schluessel);
        if let Some(s) = konto.gesperrt(jetzt) {
            return Err(Fehler::neu("kennung", sperr_text(s)));
        }
        if passwort::veraltet(&konto.passwort) {
            konto.passwort = passwort::erzeugen(pw, self.staerke());
        }
        konto.zuletzt = jetzt;
        let id = konto.id.clone();
        self.konto_merken(konto);
        Ok(self.sitzung_oeffnen(&id, bleiben, jetzt))
    }

    pub fn abmelden(&mut self, token: &str) {
        let h = geheim::sha256_hex(token);
        if self.sitzungen.remove(&h).is_some() {
            self.vergessen(ART_SITZUNG, &h);
        }
    }

    /// Konto zur gültigen Sitzung `token`.
    pub fn sitzung_konto(&self, token: &str, jetzt: i64) -> Option<&Konto> {
        let s = self.sitzungen.get(&geheim::sha256_hex(token)).filter(|s| s.ablauf > jetzt)?;
        self.konten.get(&s.konto)
    }

    /// E-Mail mit Code aus der Sitzung bestätigen.
    pub fn bestaetigen(&mut self, token: &str, code: &str, jetzt: i64) -> Ergebnis<()> {
        let id = self.sitzung_konto(token, jetzt).map(|k| k.id.clone());
        let id = id.ok_or_else(|| Fehler::neu("code", "Bitte neu anmelden."))?;
        self.code_einloesen("bestaetigung", &id, code, jetzt)?;
        if let Some(mut k) = self.konten.get(&id).cloned() {
            k.bestaetigt = true;
            self.konto_merken(k);
        }
        Ok(())
    }

    /// Code für ein neues Passwort; `None`, wenn es kein Konto mit Adresse gibt.
    pub fn passwort_vergessen(&mut self, kennung: &str, jetzt: i64) -> Option<MailCode> {
        let id = self.konto_zu(kennung)?.id.clone();
        self.code_erzeugen("passwort", &id, jetzt)
    }

    /// Neues Passwort mit Code; alle Sitzungen verfallen.
    pub fn passwort_neu(&mut self, kennung: &str, code: &str, pw: &str, jetzt: i64) -> Ergebnis<()> {
        if let Some(f) = regeln::passwort(pw) {
            return Err(f.into());
        }
        let falsch = || Fehler::neu("code", "Der Code stimmt nicht oder ist abgelaufen.");
        let id = self.konto_zu(kennung).map(|k| k.id.clone()).ok_or_else(falsch)?;
        self.code_einloesen("passwort", &id, code, jetzt)?;
        let mut k = self.konten[&id].clone();
        k.passwort = passwort::erzeugen(pw, self.staerke());
        self.konto_merken(k);
        self.sitzungen_beenden(&id);
        self.bremse.erfolg(&id);
        Ok(())
    }

    pub(super) fn konto_merken(&mut self, k: Konto) {
        let id = k.id.clone();
        self.merken(ART, &id, &k);
        self.konten.insert(id, k);
    }

    pub(super) fn sitzungen_beenden(&mut self, konto: &str) {
        let weg: Vec<String> =
            self.sitzungen.iter().filter(|(_, s)| s.konto == konto).map(|(h, _)| h.clone()).collect();
        for h in weg {
            self.sitzungen.remove(&h);
            self.vergessen(ART_SITZUNG, &h);
        }
    }

    fn sitzung_oeffnen(&mut self, id: &str, bleiben: bool, jetzt: i64) -> Angemeldet {
        let token = geheim::zufall_hex(32);
        let ablauf = jetzt + if bleiben { LANG } else { KURZ };
        let h = geheim::sha256_hex(&token);
        let s = Sitzung { konto: id.to_string(), ablauf, seit: jetzt };
        self.merken(ART_SITZUNG, &h, &s);
        self.sitzungen.insert(h, s);
        self.sitzungen_begrenzen(id, jetzt);
        let k = &self.konten[id];
        Angemeldet { konto: id.into(), nick: k.nick.clone(), sitzung: token, ablauf, bestaetigt: k.bestaetigt }
    }

    fn sitzungen_begrenzen(&mut self, id: &str, jetzt: i64) {
        let mut eigene: Vec<(i64, String)> = Vec::new();
        let mut weg: Vec<String> = Vec::new();
        for (h, s) in &self.sitzungen {
            if s.ablauf <= jetzt {
                weg.push(h.clone());
            } else if s.konto == id {
                eigene.push((s.seit, h.clone()));
            }
        }
        eigene.sort();
        let zu_viel = eigene.len().saturating_sub(MAX_SITZUNGEN);
        weg.extend(eigene.into_iter().take(zu_viel).map(|(_, h)| h));
        for h in weg {
            self.sitzungen.remove(&h);
            self.vergessen(ART_SITZUNG, &h);
        }
    }

    /// Neuer Code der Art `art`; liefert (Adresse, Nick, Code), wenn eine Adresse da ist.
    pub fn code_erzeugen(&mut self, art: &str, id: &str, jetzt: i64) -> Option<MailCode> {
        let k = self.konten.get(id)?.clone();
        let code = geheim::zahlencode();
        let c = Code { hash: geheim::sha256_hex(&format!("{id}:{code}")), ablauf: jetzt + CODE_SEKUNDEN, versuche: 0 };
        let schluessel = format!("{art}:{id}");
        self.merken(ART_CODE, &schluessel, &c);
        self.codes.insert(schluessel, c);
        Some((k.email, k.nick, code))
    }

    fn code_einloesen(&mut self, art: &str, id: &str, code: &str, jetzt: i64) -> Ergebnis<()> {
        let schluessel = format!("{art}:{id}");
        let falsch = Fehler::neu("code", "Der Code stimmt nicht oder ist abgelaufen.");
        let mut c = self.codes.get(&schluessel).cloned().ok_or(falsch.clone())?;
        let passt = geheim::gleich(&c.hash, &geheim::sha256_hex(&format!("{id}:{}", code.trim())));
        if passt && c.ablauf > jetzt && c.versuche < CODE_VERSUCHE {
            self.codes.remove(&schluessel);
            self.vergessen(ART_CODE, &schluessel);
            return Ok(());
        }
        c.versuche += 1;
        self.merken(ART_CODE, &schluessel, &c);
        self.codes.insert(schluessel, c);
        Err(falsch)
    }
}

pub fn sperr_text(s: &Sperre) -> String {
    let bis = s.bis.map_or("dauerhaft".to_string(), |b| format!("bis {}", crate::zeit::datum(b)));
    let grund = if s.grund.is_empty() { String::new() } else { format!(" Grund: {}", s.grund) };
    let art = if s.art == "bann" { "gebannt" } else { "gesperrt" };
    format!("Dieses Konto ist {art} ({bis}).{grund}")
}
