//! Einstellungen des Dienstes aus Umgebungsvariablen (nie aus dem Repository).
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Konfig {
    /// Web-Oberfläche und APIs (Standard nur lokal).
    pub web: SocketAddr,
    /// Kopplung mit dem Spielserver (nur lokal bzw. Compose-intern).
    pub kopplung: SocketAddr,
    /// `mysql://…`, `datei:<pfad>` oder `speicher`.
    pub db: String,
    /// Lese-Verbindung (Replik); leer = wie `db`.
    pub db_lesen: String,
    /// Kennung dieser Instanz (Logs, Leader-Lease); Standard zufällig.
    pub instanz: String,
    /// Gemeinsames Geheimnis mit dem Spielserver.
    pub geheimnis: String,
    /// Schlüssel für gespeicherte Zugangsdaten (SMTP-Passwort).
    pub schluessel: String,
    /// Benutzerordner des Spielservers (`karten/`, `server/einstellungen.json`).
    pub daten: PathBuf,
    pub web_dir: PathBuf,
    pub schrift_dir: PathBuf,
    /// Erster Betreiber ohne Einrichtungscode.
    pub admin_name: String,
    pub admin_passwort: String,
    /// `X-Forwarded-For` des Proxys glauben.
    pub hinter_proxy: bool,
    /// Schnelle Hashes (nur Tests).
    pub test: bool,
    /// Vorbereitung G1f: Koordinator-Adresse, Key-ID, öffentlicher Ed25519-Schlüssel (base64).
    pub koordinator_url: String,
    pub koordinator_kid: String,
    pub koordinator_schluessel: String,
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
            koordinator_url: var("NPV_KOORDINATOR_URL", ""),
            koordinator_kid: var("NPV_KOORDINATOR_KID", ""),
            koordinator_schluessel: var("NPV_KOORDINATOR_SCHLUESSEL", ""),
        };
        if k.geheimnis.len() < 32 {
            return Err("NPV_GEHEIMNIS fehlt oder ist kürzer als 32 Zeichen".into());
        }
        if k.schluessel.len() < 32 {
            return Err("NPV_SCHLUESSEL fehlt oder ist kürzer als 32 Zeichen".into());
        }
        Ok(k)
    }

    /// Für Tests: alles im Speicher, Ordner unter `daten`.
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
        }
    }
}
