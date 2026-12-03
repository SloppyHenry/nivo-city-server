//! Verwalter anlegen, Rolle ändern, sperren, löschen; eigenes Passwort ändern.
use super::verwalter::{VerwalterSicht, ROLLEN};
use super::{Ergebnis, Fehler, Kern};
use crate::{geheim, passwort, regeln};

impl Kern {
    pub fn verwalter_sicht(&self) -> Vec<VerwalterSicht> {
        let mut v: Vec<VerwalterSicht> = self.verwalter.values().map(VerwalterSicht::from).collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    /// Neuer Verwalter mit Einmal-Passwort (muss beim ersten Anmelden geändert werden).
    pub fn verwalter_anlegen(&mut self, name: &str, rolle: &str, von: &str, jetzt: i64) -> Ergebnis<String> {
        let pw = geheim::zufall_hex(8);
        self.verwalter_neu(name, rolle, &pw, true, jetzt)?;
        self.protokollieren("admin", &format!("{von}: Verwalter {name} ({rolle}) angelegt"), "", jetzt);
        Ok(pw)
    }

    /// Rolle ändern oder sperren; der letzte aktive Betreiber bleibt Betreiber.
    pub fn verwalter_aendern(
        &mut self,
        name: &str,
        rolle: &str,
        gesperrt: bool,
        von: &str,
        jetzt: i64,
    ) -> Ergebnis<()> {
        let id = regeln::schluessel(name);
        let mut v = self.verwalter.get(&id).cloned().ok_or_else(|| Fehler::neu("name", "Unbekannt"))?;
        if !ROLLEN.contains(&rolle) {
            return Err(Fehler::neu("rolle", "Unbekannte Rolle."));
        }
        let bleibt_betreiber = rolle == "betreiber" && !gesperrt;
        if v.rolle == "betreiber" && !bleibt_betreiber && self.betreiber_ausser(&id) == 0 {
            return Err(Fehler::neu("rolle", "Der letzte Betreiber bleibt Betreiber."));
        }
        v.rolle = rolle.into();
        v.gesperrt = gesperrt;
        self.verwalter_merken(v);
        if gesperrt {
            self.admin_sitzungen.retain(|_, s| regeln::schluessel(&s.name) != id);
        }
        self.protokollieren(
            "admin",
            &format!("{von}: Verwalter {name} → {rolle}{}", if gesperrt { ", gesperrt" } else { "" }),
            "",
            jetzt,
        );
        Ok(())
    }

    pub fn verwalter_loeschen(&mut self, name: &str, von: &str, jetzt: i64) -> Ergebnis<()> {
        let id = regeln::schluessel(name);
        let v = self.verwalter.get(&id).ok_or_else(|| Fehler::neu("name", "Unbekannt"))?;
        if v.rolle == "betreiber" && self.betreiber_ausser(&id) == 0 {
            return Err(Fehler::neu("rolle", "Der letzte Betreiber bleibt."));
        }
        self.verwalter.remove(&id);
        self.vergessen(super::verwalter::ART, &id);
        self.admin_sitzungen.retain(|_, s| regeln::schluessel(&s.name) != id);
        self.protokollieren("admin", &format!("{von}: Verwalter {name} gelöscht"), "", jetzt);
        Ok(())
    }

    fn betreiber_ausser(&self, id: &str) -> usize {
        self.verwalter.iter().filter(|(k, v)| k.as_str() != id && v.rolle == "betreiber" && !v.gesperrt).count()
    }

    /// Eigenes Passwort ändern (altes Passwort nötig).
    pub fn verwalter_passwort(&mut self, name: &str, alt: &str, neu: &str, jetzt: i64) -> Ergebnis<()> {
        let id = regeln::schluessel(name);
        let mut v = self.verwalter.get(&id).cloned().ok_or_else(|| Fehler::neu("name", "Unbekannt"))?;
        if !passwort::pruefen(alt, &v.passwort) {
            return Err(Fehler::neu("alt", "Das bisherige Passwort stimmt nicht."));
        }
        regeln::passwort(neu).map_or(Ok(()), |f| Err(Fehler::from(f)))?;
        v.passwort = passwort::erzeugen(neu, self.staerke());
        v.wechsel = false;
        self.verwalter_merken(v);
        self.protokollieren("admin", &format!("{name}: eigenes Passwort geändert"), "", jetzt);
        Ok(())
    }
}
