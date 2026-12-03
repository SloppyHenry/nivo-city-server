//! Austauschbare Anmeldung (Vorbereitung G1f). G1e kennt nur `Lokal`: Konten mit
//! Passwort im Dienst (Offline/LAN-Modus). G1f ergänzt `Koordinator` (zentrale
//! Identität, Ed25519-Tokens); Spiel-API und Kopplung sprechen nur über diesen Trait.
use crate::kern::konten::Angemeldet;
use crate::kern::konten_admin::Beitritt;
use crate::kern::{Ergebnis, Kern};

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

/// Quelle nach Konfiguration. Ohne Koordinator-Adresse (G1e immer) lokal.
pub fn waehlen(_koordinator_url: &str) -> Box<dyn Anmeldequelle> {
    Box::new(Lokal)
}
