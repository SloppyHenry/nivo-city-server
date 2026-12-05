//! Austauschbare Anmeldung (Vorbereitung G1f). G1e kennt nur `Lokal`: Konten mit
//! Passwort im Dienst (Offline/LAN-Modus). G1f ergänzt `Koordinator` (zentrale
//! Identität, Ed25519-Tokens); Spiel-API und Kopplung sprechen nur über diesen Trait.
use crate::kern::konten::{sperr_text, Angemeldet};
use crate::kern::konten_admin::Beitritt;
use crate::kern::{Ergebnis, Fehler, Kern};
use crate::koordinator::{konto_id, Koordinator};

/// Anmeldedaten aus der Spiel-API.
pub struct Anfrage<'a> {
    pub kennung: &'a str,
    pub passwort: &'a str,
    pub bleiben: bool,
    pub adresse: &'a str,
}

pub trait Anmeldequelle: Send + Sync {
    /// Kurzname für Oberfläche und `/api/spiel/info` (`lokal`, später `koordinator`).
    fn art(&self) -> &'static str;
    fn anmelden(&self, kern: &mut Kern, a: &Anfrage, jetzt: i64) -> Ergebnis<Angemeldet>;
    /// Token eines Spielers beim Beitritt prüfen; liefert die stabile Konto-ID.
    fn beitritt(&self, kern: &mut Kern, token: &str, jetzt: i64) -> Beitritt;
    /// Zentrale Konten, falls diese Quelle sie nutzt.
    fn koordinator(&self) -> Option<&Koordinator> {
        None
    }
}

/// Konten und Sitzungen im Dienst selbst.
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

    /// Registrieren und Anmelden laufen beim Koordinator, nicht hier.
    fn anmelden(&self, _: &mut Kern, _: &Anfrage, _: i64) -> Ergebnis<Angemeldet> {
        Err(Fehler::neu("kennung", format!("Anmeldung über den Koordinator: {}", self.url)))
    }

    fn beitritt(&self, kern: &mut Kern, token: &str, jetzt: i64) -> Beitritt {
        let adresse = kern.einstellungen.text("oeffentliche_adresse");
        // Über den Fernzugang gilt `nivo://join/<Server-ID>` als Adresse (RELAY.md).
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

/// Quelle nach Konfiguration: mit `NPV_KOORDINATOR_URL` zentrale Konten, sonst lokal.
pub fn waehlen(koordinator_url: &str) -> Box<dyn Anmeldequelle> {
    if koordinator_url.trim().is_empty() {
        return Box::new(Lokal);
    }
    Box::new(Koordinator::neu(koordinator_url))
}
