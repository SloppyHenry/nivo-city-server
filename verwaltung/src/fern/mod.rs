//! Remote access without port forwarding: the server's iroh key (= server ID),
//! endpoint, server password, registration with the coordinator.
//! Players connect via QUIC directly (hole punching) or via the relay; every stream
//! is forwarded locally to the game server (WebSocket) or to `/api/spiel`.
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

/// A running connection (for `/admin` and the report to the coordinator).
#[derive(Debug, Clone, Serialize)]
pub struct Verbindung {
    /// Short form of the player's node ID.
    pub knoten: String,
    pub seit: i64,
    pub direkt: bool,
    pub rtt_ms: u64,
    /// Peer (IP:port or relay URL).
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
    /// Last state of the registration with the coordinator (for `/admin`).
    pub status: Mutex<String>,
    pub verbindungen: Mutex<HashMap<usize, Verbindung>>,
    /// Bytes via the relay since startup.
    pub relay_bytes: AtomicU64,
    pub endpoint: Endpoint,
    /// Actual address of our own web API (target of the account streams).
    pub web: std::net::SocketAddr,
    datei: PathBuf,
    tresor: Tresor,
}

pub type FernRef = Arc<Fern>;

/// Full server ID of this process (for account token `aud`); set at startup by [`id_festlegen`]
/// even without remote access, so central accounts always have a target.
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

    /// Set the password (empty = off); all tokens expire, all guests are kicked.
    pub fn passwort_setzen(&self, passwort: &str) {
        self.zugang.lock().unwrap_or_else(|e| e.into_inner()).setzen(passwort);
        self.zugang_speichern();
        self.alle_trennen();
    }

    /// Discard tokens and close all connections.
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

    /// (direct, via relay) of the running connections.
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

    /// Invite link for the current code (or the full ID as long as there is no code).
    pub fn link(&self) -> String {
        let c = self.code.lock().unwrap_or_else(|e| e.into_inner()).clone();
        format!("nivo://join/{}", if c.is_empty() { &self.id } else { &c })
    }
}

/// Relay setting from a URL; empty or `aus` disables the relay.
pub fn relay_modus(url: &str) -> RelayMode {
    match url.parse::<RelayUrl>() {
        Ok(u) if !url.is_empty() && url != "aus" => RelayMode::Custom(RelayMap::from(u)),
        _ => RelayMode::Disabled,
    }
}

/// Server ID from the remote-access key (created if missing), also when remote access is off:
/// without it a server with neither `oeffentliche_adresse` nor remote access would have no
/// `konten_ziel` and no player could log in with a central account.
pub fn id_festlegen(k: &crate::konfig::Konfig) -> Result<String, String> {
    let s = schluessel::laden_oder_erzeugen(&k.daten.join("server").join("iroh.key"), &k.schluessel)?;
    let id = melden::id_text(&s.public());
    let _ = SERVER_ID.set(id.clone());
    Ok(id)
}

/// Load the key, bind the endpoint, start accepting and registering.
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
    // Fixed port only if requested (e.g. port forwarding in the home network); otherwise any.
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
