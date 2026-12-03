//! Dauerhafte Ablage: MariaDB im Betrieb, eine JSON-Datei für Entwicklung und
//! Ende-zu-Ende-Tests ohne Datenbank, nur Speicher für Unit-Tests.
mod datei;
mod maria;

use crate::kern::{Aenderung, ChatZeile, Eintrag, Satz};

pub use datei::DateiAblage;
pub use maria::MariaAblage;

/// Inhalt beim Start.
pub type Bestand = (Vec<Satz>, Vec<Eintrag>, Vec<ChatZeile>);

pub enum Ablage {
    Speicher,
    Datei(DateiAblage),
    Maria(MariaAblage),
}

impl Ablage {
    /// Aus der Adresse: `mysql://…`, `datei:<pfad>` oder `speicher`.
    pub async fn oeffnen(adresse: &str) -> Result<Ablage, String> {
        if adresse == "speicher" {
            Ok(Ablage::Speicher)
        } else if let Some(pfad) = adresse.strip_prefix("datei:") {
            Ok(Ablage::Datei(DateiAblage::oeffnen(pfad)?))
        } else if adresse.starts_with("mysql://") || adresse.starts_with("mariadb://") {
            Ok(Ablage::Maria(MariaAblage::oeffnen(&adresse.replacen("mariadb://", "mysql://", 1)).await?))
        } else {
            Err("NPV_DB muss mysql://…, datei:<pfad> oder speicher sein".into())
        }
    }

    pub async fn laden(&mut self) -> Result<Bestand, String> {
        match self {
            Ablage::Speicher => Ok((vec![], vec![], vec![])),
            Ablage::Datei(d) => Ok(d.laden()),
            Ablage::Maria(m) => m.laden().await,
        }
    }

    pub async fn schreiben(&mut self, aenderungen: Vec<Aenderung>) -> Result<(), String> {
        if aenderungen.is_empty() {
            return Ok(());
        }
        match self {
            Ablage::Speicher => Ok(()),
            Ablage::Datei(d) => d.schreiben(aenderungen),
            Ablage::Maria(m) => m.schreiben(aenderungen).await,
        }
    }
}
