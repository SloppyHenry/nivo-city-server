//! Bremse gegen Durchprobieren: ab 5 Fehlversuchen je Schlüssel wachsende Wartezeit
//! 2^(n−5) s, höchstens 15 min. Schlüssel sind Name und Adresse getrennt.
use std::collections::HashMap;

const FREI: u32 = 5;
const MAX_WARTEN: i64 = 900;
/// So viele Schlüssel merkt sich die Bremse höchstens (älteste fallen weg).
const MAX_EINTRAEGE: usize = 10_000;

#[derive(Default)]
pub struct Bremse {
    eintraege: HashMap<String, (u32, i64)>,
    /// Seit dem letzten [`Bremse::aenderungen`] geänderte Schlüssel (für die Ablage).
    geaendert: Vec<String>,
}

impl Bremse {
    /// Sekunden, die `schluessel` noch warten muss.
    pub fn warten(&self, schluessel: &str, jetzt: i64) -> i64 {
        match self.eintraege.get(schluessel) {
            Some(&(n, seit)) if n >= FREI => {
                let dauer = (1i64 << (n - FREI).min(20)).min(MAX_WARTEN);
                (seit + dauer - jetzt).max(0)
            }
            _ => 0,
        }
    }

    pub fn fehler(&mut self, schluessel: &str, jetzt: i64) {
        if self.eintraege.len() >= MAX_EINTRAEGE {
            self.aufraeumen(jetzt);
        }
        let e = self.eintraege.entry(schluessel.to_string()).or_insert((0, jetzt));
        *e = (e.0 + 1, jetzt);
        self.geaendert.push(schluessel.to_string());
    }

    pub fn erfolg(&mut self, schluessel: &str) {
        if self.eintraege.remove(schluessel).is_some() {
            self.geaendert.push(schluessel.to_string());
        }
    }

    /// Eintrag aus der Ablage übernehmen (`[anzahl, seit]`).
    pub fn setzen(&mut self, schluessel: String, daten: &serde_json::Value) {
        let n = daten[0].as_u64().unwrap_or(0) as u32;
        self.eintraege.insert(schluessel, (n, daten[1].as_i64().unwrap_or(0)));
    }

    /// Geänderte Einträge: (Schlüssel, `Some([anzahl, seit])` oder `None` = gelöscht).
    pub fn aenderungen(&mut self) -> Vec<(String, Option<serde_json::Value>)> {
        let mut keys = std::mem::take(&mut self.geaendert);
        keys.dedup();
        keys.into_iter().map(|k| (k.clone(), self.eintraege.get(&k).map(|(n, t)| serde_json::json!([n, t])))).collect()
    }

    pub fn leeren(&mut self) {
        self.eintraege.clear();
    }

    fn aufraeumen(&mut self, jetzt: i64) {
        self.eintraege.retain(|_, (_, seit)| jetzt - *seit < MAX_WARTEN);
        if self.eintraege.len() >= MAX_EINTRAEGE {
            self.eintraege.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erst_ab_fuenf_fehlern() {
        let mut b = Bremse::default();
        for _ in 0..4 {
            b.fehler("anna", 100);
        }
        assert_eq!(b.warten("anna", 100), 0);
        b.fehler("anna", 100);
        assert_eq!(b.warten("anna", 100), 1);
        b.fehler("anna", 100);
        assert_eq!(b.warten("anna", 100), 2);
        assert_eq!(b.warten("anna", 102), 0);
        assert_eq!(b.warten("ben", 100), 0);
        b.erfolg("anna");
        assert_eq!(b.warten("anna", 100), 0);
    }

    #[test]
    fn hoechstens_15_minuten() {
        let mut b = Bremse::default();
        for _ in 0..40 {
            b.fehler("x", 0);
        }
        assert_eq!(b.warten("x", 0), 900);
    }
}
