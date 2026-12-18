//! Service settings from environment variables (never from the repository).
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Konfig {
    /// Web UI and APIs (local only by default).
    pub web: SocketAddr,
    /// Coupling with the game server (local or compose-internal only).
    pub kopplung: SocketAddr,
    /// `mysql://…`, `datei:<pfad>` or `speicher`.
    pub db: String,
    /// Read connection (replica); empty = same as `db`.
    pub db_lesen: String,
    /// ID of this instance (logs, leader lease); random by default.
    pub instanz: String,
    /// Shared secret with the game server.
    pub geheimnis: String,
    /// Key for stored credentials (SMTP password).
    pub schluessel: String,
    /// User folder of the game server (`karten/`, `server/einstellungen.json`).
    pub daten: PathBuf,
    pub web_dir: PathBuf,
    pub schrift_dir: PathBuf,
    /// First operator without a setup code.
    pub admin_name: String,
    pub admin_passwort: String,
    /// Trust the proxy's `X-Forwarded-For`.
    pub hinter_proxy: bool,
    /// Fast hashes (tests only).
    pub test: bool,
    /// Coordinator address, key ID, public Ed25519 key (base64).
    pub koordinator_url: String,
    pub koordinator_kid: String,
    pub koordinator_schluessel: String,
    /// Remote access without port forwarding: UDP address of the iroh endpoint; `None` = off.
    pub fern: Option<SocketAddr>,
    /// Relay for the fallback; empty = none.
    pub relay_url: String,
    /// Coordinator for server ID and invite code; empty = do not register.
    pub vermittlung_url: String,
    /// Game server the iroh streams go to.
    pub spiel_ws: String,
}

/// Default coordinator and relay.
pub const KOORDINATOR: &str = "https://nivo-game.de";
pub const RELAY: &str = "https://relay.nivo-game.de";

/// `NPV_FERN`: `aus` or a UDP address (default `0.0.0.0:0`, any free port).
fn fern() -> Result<Option<SocketAddr>, String> {
    match var("NPV_FERN", "0.0.0.0:0").as_str() {
        "aus" | "0" => Ok(None),
        t => t.parse().map(Some).map_err(|_| "NPV_FERN: `aus` oder eine Adresse wie 0.0.0.0:24563".into()),
    }
}

/// `NPV_KOORDINATOR_URL`; central accounts are always on, so empty or unset means [KOORDINATOR].
pub fn koordinator_aus(wert: Option<&str>) -> String {
    match wert.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => v.trim_end_matches('/').to_string(),
        None => KOORDINATOR.to_string(),
    }
}

fn koordinator() -> String {
    koordinator_aus(std::env::var("NPV_KOORDINATOR_URL").ok().as_deref())
}

/// Empty or `aus` means disabled.
fn an(k: &str, standard: &str) -> String {
    let v = var(k, standard);
    if v == "aus" {
        String::new()
    } else {
        v
    }
}

fn var(k: &str, standard: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| standard.to_string())
}

fn adresse(k: &str, standard: &str) -> Result<SocketAddr, String> {
    var(k, standard).parse().map_err(|_| format!("{k}: keine Adresse wie 127.0.0.1:24561"))
}

impl Konfig {
    pub fn aus_umgebung() -> Result<Konfig, String> {
        let k = Konfig {
            web: adresse("NPV_WEB", "127.0.0.1:24561")?,
            kopplung: adresse("NPV_KOPPLUNG", "127.0.0.1:24562")?,
            db: var("NPV_DB", "datei:verwaltung.json"),
            db_lesen: var("NPV_DB_LESEN", ""),
            instanz: var("NPV_INSTANZ", &format!("npv-{}", crate::geheim::zufall_hex(4))),
            geheimnis: var("NPV_GEHEIMNIS", ""),
            schluessel: var("NPV_SCHLUESSEL", ""),
            daten: var("NPV_DATEN", "daten").into(),
            web_dir: var("NPV_WEB_DIR", "web").into(),
            schrift_dir: var("NPV_SCHRIFT_DIR", "../../assets/fonts").into(),
            admin_name: var("NPV_ADMIN_NAME", ""),
            admin_passwort: var("NPV_ADMIN_PASSWORT", ""),
            hinter_proxy: var("NPV_PROXY", "0") == "1",
            test: var("NPV_TEST", "0") == "1",
            koordinator_url: koordinator(),
            koordinator_kid: var("NPV_KOORDINATOR_KID", ""),
            koordinator_schluessel: var("NPV_KOORDINATOR_SCHLUESSEL", ""),
            fern: fern()?,
            relay_url: an("NPV_RELAY_URL", RELAY),
            vermittlung_url: an("NPV_VERMITTLUNG", &koordinator()),
            spiel_ws: var("NPV_SPIEL_WS", "ws://127.0.0.1:24560"),
        };
        if k.geheimnis.len() < 32 {
            return Err("NPV_GEHEIMNIS fehlt oder ist kürzer als 32 Zeichen".into());
        }
        if k.schluessel.len() < 32 {
            return Err("NPV_SCHLUESSEL fehlt oder ist kürzer als 32 Zeichen".into());
        }
        Ok(k)
    }

    /// For tests: everything in memory, folders under `daten`.
    pub fn test(daten: PathBuf) -> Konfig {
        Konfig {
            web: "127.0.0.1:0".parse().unwrap(),
            kopplung: "127.0.0.1:0".parse().unwrap(),
            db: "speicher".into(),
            db_lesen: String::new(),
            instanz: format!("test-{}", crate::geheim::zufall_hex(4)),
            geheimnis: "g".repeat(32),
            schluessel: "s".repeat(32),
            daten,
            web_dir: "web".into(),
            schrift_dir: "../../assets/fonts".into(),
            admin_name: String::new(),
            admin_passwort: String::new(),
            hinter_proxy: false,
            test: true,
            koordinator_url: String::new(),
            koordinator_kid: String::new(),
            koordinator_schluessel: String::new(),
            fern: None,
            relay_url: String::new(),
            vermittlung_url: String::new(),
            spiel_ws: "ws://127.0.0.1:24560".into(),
        }
    }
}

#[cfg(test)]
mod koordinator_tests {
    use super::*;

    #[test]
    fn koordinator_immer_gesetzt() {
        assert_eq!(koordinator_aus(None), KOORDINATOR);
        assert_eq!(koordinator_aus(Some("")), KOORDINATOR);
        assert_eq!(koordinator_aus(Some("  ")), KOORDINATOR);
        assert_eq!(koordinator_aus(Some("http://127.0.0.1:24570/")), "http://127.0.0.1:24570");
    }
}
