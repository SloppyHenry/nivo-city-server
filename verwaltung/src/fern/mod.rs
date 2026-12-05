//! Fernzugang ohne Portfreigabe (`nivo-city/docs/server/RELAY.md`): iroh-Schlüssel des
//! Servers (= Server-ID), Endpoint, Serverpasswort, Anmeldung beim Koordinator.
//! Spieler verbinden sich per QUIC direkt (Hole Punching) oder übers Relay; jeder Strom
//! geht lokal an den Spielserver (WebSocket) oder an `/api/spiel` weiter.
pub mod anmeldung;
pub mod annahme;
pub mod melden;
pub mod rahmen;
pub mod schluessel;
pub mod zugang;

use crate::app::Geteilt;
use crate::tresor::Tresor;
use iroh::endpoint::{presets, Connection};
use iroh::{Endpoint, RelayMap, RelayMode, RelayUrl, SecretKey};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use zugang::{Gespeichert, Zugang};

/// Eine laufende Verbindung (für `/admin` und die Meldung an den Koordinator).
#[derive(Debug, Clone, Serialize)]
pub struct Verbindung {
    /// Kurzform der Spieler-Knoten-ID.
    pub knoten: String,
    pub seit: i64,
    pub direkt: bool,
    pub rtt_ms: u64,
    /// Gegenstelle (IP:Port oder Relay-URL).
    pub weg: String,
    #[serde(skip)]
    pub leitung: Option<Connection>,
}

pub struct Fern {
    pub schluessel: SecretKey,
    /// Volle Server-ID (Base32).
    pub id: String,
    pub zugang: Mutex<Zugang>,
    pub code: Mutex<String>,
    /// Letzter Stand der Anmeldung beim Koordinator (für `/admin`).
    pub status: Mutex<String>,
    pub verbindungen: Mutex<HashMap<usize, Verbindung>>,
    /// Bytes über das Relay seit dem Start.
    pub relay_bytes: AtomicU64,
    pub endpoint: Endpoint,
    /// Tatsächliche Adresse der eigenen Web-API (Ziel der Konto-Ströme).
    pub web: std::net::SocketAddr,
    datei: PathBuf,
    tresor: Tresor,
}

pub type FernRef = Arc<Fern>;

/// Volle Server-ID dieses Prozesses, sobald der Fernzugang läuft (für Konto-Token `aud`).
pub static SERVER_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();

impl Fern {
    pub fn zugang_speichern(&self) {
        let z = self.zugang.lock().unwrap_or_else(|e| e.into_inner()).daten.clone();
        let text = serde_json::to_string(&z).unwrap_or_default();
        if let Some(o) = self.datei.parent() {
            let _ = std::fs::create_dir_all(o);
        }
        if let Err(e) = std::fs::write(&self.datei, self.tresor.datei_zu(text.as_bytes())) {
            tracing::error!("Serverpasswort nicht gespeichert: {e}");
        }
    }

    /// Passwort setzen (leer = aus); alle Token verfallen, alle Gäste fliegen hinaus.
    pub fn passwort_setzen(&self, passwort: &str) {
        self.zugang.lock().unwrap_or_else(|e| e.into_inner()).setzen(passwort);
        self.zugang_speichern();
        self.alle_trennen();
    }

    /// Token verwerfen und alle Verbindungen schließen.
    pub fn alle_trennen(&self) {
        self.zugang.lock().unwrap_or_else(|e| e.into_inner()).token_verwerfen();
        self.zugang_speichern();
        for v in self.verbindungen.lock().unwrap_or_else(|e| e.into_inner()).values() {
            if let Some(c) = &v.leitung {
                c.close(2u32.into(), b"Zugang geaendert");
            }
        }
    }

    pub fn passwort_noetig(&self) -> bool {
        self.zugang.lock().unwrap_or_else(|e| e.into_inner()).noetig()
    }

    /// (direkt, über Relay) der laufenden Verbindungen.
    pub fn zaehlen(&self) -> (usize, usize) {
        let v = self.verbindungen.lock().unwrap_or_else(|e| e.into_inner());
        let d = v.values().filter(|x| x.direkt).count();
        (d, v.len() - d)
    }

    pub fn liste(&self) -> Vec<Verbindung> {
        let mut v: Vec<_> = self.verbindungen.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
        v.sort_by_key(|x| x.seit);
        v
    }

    pub fn relay_bytes(&self) -> u64 {
        self.relay_bytes.load(Ordering::Relaxed)
    }

    /// Einladungslink zum aktuellen Code (oder zur vollen ID, solange es keinen Code gibt).
    pub fn link(&self) -> String {
        let c = self.code.lock().unwrap_or_else(|e| e.into_inner()).clone();
        format!("nivo://join/{}", if c.is_empty() { &self.id } else { &c })
    }
}

/// Relay-Einstellung aus einer URL; leer oder `aus` schaltet das Relay ab.
pub fn relay_modus(url: &str) -> RelayMode {
    match url.parse::<RelayUrl>() {
        Ok(u) if !url.is_empty() && url != "aus" => RelayMode::Custom(RelayMap::from(u)),
        _ => RelayMode::Disabled,
    }
}

/// Schlüssel laden, Endpoint binden, Annahme und Anmeldung starten.
pub async fn starten(app: &Geteilt, web: std::net::SocketAddr) -> Result<FernRef, String> {
    let k = &app.konfig;
    let ordner = k.daten.join("server");
    let schluessel = schluessel::laden_oder_erzeugen(&ordner.join("iroh.key"), &k.schluessel)?;
    let tresor = Tresor::ableiten(&k.schluessel, "zugang");
    let datei = ordner.join("zugang.dat");
    let gespeichert: Gespeichert = std::fs::read(&datei)
        .ok()
        .and_then(|d| tresor.datei_auf(&d).ok())
        .and_then(|(klar, _)| serde_json::from_slice(&klar).ok())
        .unwrap_or_default();
    let mut zugang = Zugang::neu(gespeichert);
    zugang.test = k.test;
    let mut b = Endpoint::builder(presets::Minimal)
        .secret_key(schluessel.clone())
        .alpns(vec![rahmen::ALPN.to_vec()])
        .relay_mode(relay_modus(&k.relay_url));
    // Fester Port nur, wenn verlangt (z. B. Portfreigabe im Heimnetz); sonst frei.
    if let Some(a) = k.fern.filter(|a| a.port() != 0) {
        b = b.bind_addr(a).map_err(|e| format!("NPV_FERN: {e}"))?;
    }
    let endpoint = b.bind().await.map_err(|e| format!("iroh: {e}"))?;
    let fern = Arc::new(Fern {
        id: melden::id_text(&schluessel.public()),
        schluessel,
        zugang: Mutex::new(zugang),
        code: Mutex::new(String::new()),
        status: Mutex::new("noch nicht gemeldet".into()),
        verbindungen: Mutex::new(HashMap::new()),
        relay_bytes: AtomicU64::new(0),
        endpoint,
        web,
        datei,
        tresor,
    });
    let _ = SERVER_ID.set(fern.id.clone());
    tracing::info!(id = %fern.id, "Fernzugang bereit (Server-ID)");
    tokio::spawn(annahme::schleife(app.clone(), fern.clone()));
    tokio::spawn(anmeldung::schleife(app.clone(), fern.clone()));
    Ok(fern)
}
