//! Game server metrics (every 5 s) with history of the last hour and peaks.
use super::Kern;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;

pub const ART: &str = "statistik";
/// Points in the history: one hour at 5 s.
pub const PUNKTE: usize = 720;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Punkt {
    pub zeit: i64,
    pub online: i64,
    pub tick_ms: f64,
    pub tick_max_ms: f64,
    /// Process CPU in percent of one core; negative = unknown.
    pub cpu: f64,
    pub speicher: i64,
    pub nachrichten_s: f64,
    pub bytes_s: f64,
}

#[derive(Debug, Default, Serialize)]
pub struct Messwerte {
    pub verlauf: VecDeque<Punkt>,
    pub laufzeit: i64,
    pub karte: String,
    pub verbunden: bool,
    pub hoechst_heute: i64,
    pub hoechst_gesamt: i64,
    pub tag: i64,
    /// Map versions the running game server loads; None until it reports them (older servers never do).
    pub kartenformat: Option<crate::karten_inhalt::Kann>,
}

impl Kern {
    /// Take over the game server's `messwerte` report.
    pub fn messwerte_nehmen(&mut self, m: &Value, jetzt: i64) {
        let mut p: Punkt = serde_json::from_value(m.clone()).unwrap_or_default();
        p.zeit = jetzt;
        let w = &mut self.messwerte;
        w.laufzeit = m["laufzeit"].as_i64().unwrap_or(0);
        w.karte = crate::regeln::reiner_text(m["karte"].as_str().unwrap_or(""), 60);
        w.kartenformat = crate::karten_inhalt::Kann::aus(&m["kartenformat"]);
        if w.tag != jetzt / 86_400 {
            w.tag = jetzt / 86_400;
            w.hoechst_heute = 0;
        }
        w.hoechst_heute = w.hoechst_heute.max(p.online);
        let neuer_rekord = p.online > w.hoechst_gesamt;
        w.hoechst_gesamt = w.hoechst_gesamt.max(p.online);
        w.verlauf.push_back(p);
        while w.verlauf.len() > PUNKTE {
            w.verlauf.pop_front();
        }
        if neuer_rekord {
            let h = self.messwerte.hoechst_gesamt;
            self.merken(ART, "hoechst_gesamt", &h);
        }
    }

    /// Players online according to the game server (account ID → since).
    pub fn online_setzen(&mut self, konto: &str, online: bool, jetzt: i64) {
        if online {
            self.online.insert(konto.into(), jetzt);
        } else {
            self.online.remove(konto);
        }
    }
}
