//! Pluggable login source. `Lokal`: accounts with passwords in the service
//! (offline/LAN mode). `Koordinator`: central identity with Ed25519 tokens.
//! Game API and coupling only talk through this trait.
use crate::kern::konten::{sperr_text, Angemeldet};
use crate::kern::konten_admin::Beitritt;
use crate::kern::{Ergebnis, Fehler, Kern};
use crate::koordinator::{konto_id, Koordinator};

/// Login data from the game API.
pub struct Anfrage<'a> {
    pub kennung: &'a str,
    pub passwort: &'a str,
    pub bleiben: bool,
    pub adresse: &'a str,
}

pub trait Anmeldequelle: Send + Sync {
    /// Short name for the UI and `/api/spiel/info` (`lokal` or `koordinator`).
    fn art(&self) -> &'static str;
    fn anmelden(&self, kern: &mut Kern, a: &Anfrage, jetzt: i64) -> Ergebnis<Angemeldet>;
    /// Check a player's token when joining; returns the stable account ID.
    fn beitritt(&self, kern: &mut Kern, token: &str, jetzt: i64) -> Beitritt;
    /// Zentrale Konten, falls diese Quelle sie nutzt.
    fn koordinator(&self) -> Option<&Koordinator> {
        None
    }
}

/// Accounts and sessions in the service itself.
pub struct Lokal;

impl Anmeldequelle for Lokal {
    fn art(&self) -> &'static str {
        "lokal"
    }

    fn anmelden(&self, kern: &mut Kern, a: &Anfrage, jetzt: i64) -> Ergebnis<Angemeldet> {
        kern.anmelden(a.kennung, a.passwort, a.bleiben, a.adresse, jetzt)
    }

    fn beitritt(&self, kern: &mut Kern, token: &str, jetzt: i64) -> Beitritt {
        kern.beitritt(token, jetzt)
    }
}

impl Anmeldequelle for Koordinator {
    fn art(&self) -> &'static str {
        "koordinator"
    }

    /// Registering and logging in happen at the coordinator, not here.
    fn anmelden(&self, _: &mut Kern, _: &Anfrage, _: i64) -> Ergebnis<Angemeldet> {
        Err(Fehler::neu("kennung", format!("Anmeldung über den Koordinator: {}", self.url)))
    }

    fn beitritt(&self, kern: &mut Kern, token: &str, jetzt: i64) -> Beitritt {
        let adresse = kern.einstellungen.text("oeffentliche_adresse");
        // Via remote access the address is `nivo://join/<server ID>`.
        let fern = crate::fern::SERVER_ID.get().map(|id| format!("nivo://join/{id}")).unwrap_or_default();
        let i = match self.pruefen(token, jetzt, adresse.trim()).or_else(|e| match fern.is_empty() {
            true => Err(e),
            false => self.pruefen(token, jetzt, &fern),
        }) {
            Ok(i) => i,
            Err(grund) => return Beitritt::Nein(grund),
        };
        let konto = konto_id(i.sub);
        let lokal = kern.konten.get(&konto);
        if let Some(s) = lokal.and_then(|k| k.gesperrt(jetzt)) {
            return Beitritt::Nein(sperr_text(s));
        }
        if kern.einstellungen.wahr("whitelist") && !lokal.is_some_and(|k| k.whitelist) {
            return Beitritt::Nein("Dieser Server lässt nur eingetragene Konten herein.".into());
        }
        Beitritt::Ja { konto, nick: i.name }
    }

    fn koordinator(&self) -> Option<&Koordinator> {
        Some(self)
    }
}

/// Source by configuration: central accounts with `NPV_KOORDINATOR_URL`, otherwise local.
pub fn waehlen(koordinator_url: &str) -> Box<dyn Anmeldequelle> {
    if koordinator_url.trim().is_empty() {
        return Box::new(Lokal);
    }
    Box::new(Koordinator::neu(koordinator_url))
}
