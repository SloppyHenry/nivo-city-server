//! Verwaltung der Spielerkonten und die Beitrittsprüfung für den Spielserver.
use super::konten::{sperr_text, Konto, Sperre};
use super::{Ergebnis, Fehler, Kern};
use serde::Serialize;

/// Ein Konto, wie die Oberfläche es sieht (ohne Hash).
#[derive(Debug, Clone, Serialize)]
pub struct KontoSicht {
    pub id: String,
    pub nick: String,
    pub email: String,
    pub bestaetigt: bool,
    pub angelegt: i64,
    pub zuletzt: i64,
    pub online: bool,
    pub sperre: Option<Sperre>,
    pub stumm_bis: i64,
    pub whitelist: bool,
}

/// Ergebnis der Token-Prüfung für den Spielserver.
#[derive(Debug, Clone, PartialEq)]
pub enum Beitritt {
    Ja { konto: String, nick: String },
    Nein(String),
}

impl Kern {
    pub fn konten_sicht(&self, jetzt: i64) -> Vec<KontoSicht> {
        let mut out: Vec<KontoSicht> = self.konten.values().map(|k| self.sicht(k, jetzt)).collect();
        out.sort_by(|a, b| b.online.cmp(&a.online).then(b.zuletzt.cmp(&a.zuletzt)));
        out
    }

    fn sicht(&self, k: &Konto, jetzt: i64) -> KontoSicht {
        KontoSicht {
            id: k.id.clone(),
            nick: k.nick.clone(),
            email: k.email.clone(),
            bestaetigt: k.bestaetigt,
            angelegt: k.angelegt,
            zuletzt: k.zuletzt,
            online: self.online.contains_key(&k.id),
            sperre: k.gesperrt(jetzt).cloned(),
            stumm_bis: k.stumm_bis,
            whitelist: k.whitelist,
        }
    }

    /// Darf das Token beitreten? Prüft Sitzung, Sperre, Whitelist und Bestätigung.
    pub fn beitritt(&mut self, token: &str, jetzt: i64) -> Beitritt {
        let Some(k) = self.sitzung_konto(token, jetzt).cloned() else {
            return Beitritt::Nein("Bitte neu anmelden".into());
        };
        if let Some(s) = k.gesperrt(jetzt) {
            return Beitritt::Nein(sperr_text(s));
        }
        if self.einstellungen.wahr("whitelist") && !k.whitelist {
            return Beitritt::Nein("Dieser Server lässt nur eingetragene Konten herein.".into());
        }
        if self.einstellungen.wahr("email_bestaetigung") && self.mail_moeglich() && !k.bestaetigt {
            return Beitritt::Nein("Bitte zuerst die E-Mail-Adresse bestätigen.".into());
        }
        let mut k = k;
        k.zuletzt = jetzt;
        let (konto, nick) = (k.id.clone(), k.nick.clone());
        self.konto_merken(k);
        Beitritt::Ja { konto, nick }
    }

    fn konto_aendern(&mut self, id: &str, f: impl FnOnce(&mut Konto)) -> Ergebnis<Konto> {
        let mut k = self.konten.get(id).cloned().ok_or_else(|| Fehler::neu("konto", "Konto unbekannt"))?;
        f(&mut k);
        self.konto_merken(k.clone());
        Ok(k)
    }

    /// Sperren oder bannen (`art` = `sperre`/`bann`); beendet alle Sitzungen.
    pub fn sperren(
        &mut self,
        id: &str,
        bis: Option<i64>,
        grund: &str,
        art: &str,
        von: &str,
        jetzt: i64,
    ) -> Ergebnis<()> {
        let art = if art == "bann" { "bann" } else { "sperre" };
        let bis = if art == "bann" { None } else { bis };
        let grund = crate::regeln::reiner_text(grund, 200);
        let s = Sperre { bis, grund: grund.clone(), art: art.into() };
        let k = self.konto_aendern(id, |k| k.sperre = Some(s))?;
        self.sitzungen_beenden(id);
        self.protokollieren("admin", &format!("{von}: {} {art} ({grund})", k.nick), id, jetzt);
        Ok(())
    }

    pub fn entsperren(&mut self, id: &str, von: &str, jetzt: i64) -> Ergebnis<()> {
        let k = self.konto_aendern(id, |k| k.sperre = None)?;
        self.protokollieren("admin", &format!("{von}: {} entsperrt", k.nick), id, jetzt);
        Ok(())
    }

    pub fn stumm(&mut self, id: &str, bis: i64, von: &str, jetzt: i64) -> Ergebnis<()> {
        let k = self.konto_aendern(id, |k| k.stumm_bis = bis)?;
        let was =
            if bis > jetzt { format!("stumm bis {}", crate::zeit::datum(bis)) } else { "nicht mehr stumm".into() };
        self.protokollieren("chat_mod", &format!("{von}: {} {was}", k.nick), id, jetzt);
        Ok(())
    }

    pub fn whitelist_setzen(&mut self, id: &str, an: bool, von: &str, jetzt: i64) -> Ergebnis<()> {
        let k = self.konto_aendern(id, |k| k.whitelist = an)?;
        let was = if an { "auf die Whitelist" } else { "von der Whitelist" };
        self.protokollieren("admin", &format!("{von}: {} {was}", k.nick), id, jetzt);
        Ok(())
    }

    /// Einmal-Code für ein neues Passwort, den der Betreiber weitergibt.
    pub fn passwort_code(&mut self, id: &str, von: &str, jetzt: i64) -> Ergebnis<String> {
        let (_, nick, code) =
            self.code_erzeugen("passwort", id, jetzt).ok_or_else(|| Fehler::neu("konto", "Konto unbekannt"))?;
        self.protokollieren("admin", &format!("{von}: Passwort-Code für {nick}"), id, jetzt);
        Ok(code)
    }

    pub fn konto_loeschen(&mut self, id: &str, von: &str, jetzt: i64) -> Ergebnis<()> {
        let k = self.konten.remove(id).ok_or_else(|| Fehler::neu("konto", "Konto unbekannt"))?;
        self.vergessen(super::konten::ART, id);
        self.sitzungen_beenden(id);
        self.protokollieren("admin", &format!("{von}: Konto {} gelöscht", k.nick), "", jetzt);
        Ok(())
    }
}
