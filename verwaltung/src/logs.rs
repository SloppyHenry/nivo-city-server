//! Protokollierung: JSON-Zeilen mit Instanz-ID (Standard) oder Text (`NPV_LOG=text`).
//! Zugangsdaten werden nirgends protokolliert.
use std::io::Write;

/// Schreibt jede JSON-Zeile mit vorangestelltem Feld `instanz`.
struct MitInstanz {
    instanz: String,
}

impl Write for MitInstanz {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut out = std::io::stdout().lock();
        match buf.split_first() {
            Some((b'{', rest)) => {
                write!(out, "{{\"instanz\":{},", serde_json::Value::from(self.instanz.as_str()))?;
                out.write_all(rest)?;
            }
            _ => out.write_all(buf)?,
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stdout().flush()
    }
}

/// Einrichten; `instanz` erscheint in jeder JSON-Zeile.
pub fn einrichten(instanz: &str) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    if std::env::var("NPV_LOG").as_deref() == Ok("text") {
        tracing_subscriber::fmt().with_env_filter(filter).init();
        return;
    }
    let instanz = instanz.to_string();
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(filter)
        .with_current_span(false)
        .with_writer(move || MitInstanz { instanz: instanz.clone() })
        .init();
}
