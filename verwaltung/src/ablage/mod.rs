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
    /// Aus der Adresse: `mysql://…`, `datei:<pfad>` oder `speicher`. `schluessel` ist
    /// `NPV_SCHLUESSEL`; daraus entstehen die Unterschlüssel für Datei und Chat.
    pub async fn oeffnen(adresse: &str, lese_adresse: &str, schluessel: &str) -> Result<Ablage, String> {
        let tresor = |zweck| crate::tresor::Tresor::ableiten(schluessel, zweck);
        if adresse == "speicher" {
            Ok(Ablage::Speicher)
        } else if let Some(pfad) = adresse.strip_prefix("datei:") {
            Ok(Ablage::Datei(DateiAblage::oeffnen(pfad, tresor("ablage"))?))
        } else if adresse.starts_with("mysql://") || adresse.starts_with("mariadb://") {
            Ok(Ablage::Maria(MariaAblage::oeffnen(&mysql(adresse), &mysql(lese_adresse), tresor("chat")).await?))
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

    /// Schreibt und liefert den neuen Stand (zählt jeden Schreibvorgang aller Instanzen).
    pub async fn schreiben(&mut self, aenderungen: Vec<Aenderung>) -> Result<i64, String> {
        if aenderungen.is_empty() {
            return self.stand().await;
        }
        match self {
            Ablage::Speicher => Ok(0),
            Ablage::Datei(d) => d.schreiben(aenderungen),
            Ablage::Maria(m) => m.schreiben(aenderungen).await,
        }
    }

    /// Aktueller Stand; ist er größer als der eigene, hat eine andere Instanz geschrieben.
    pub async fn stand(&mut self) -> Result<i64, String> {
        match self {
            Ablage::Speicher => Ok(0),
            Ablage::Datei(d) => Ok(d.stand()),
            Ablage::Maria(m) => m.stand().await,
        }
    }

    /// Leader-Lease `name` für `instanz` bis `jetzt + dauer` holen bzw. verlängern; true,
    /// wenn diese Instanz führt. Ohne Datenbank führt jede Instanz (nur eine läuft).
    pub async fn fuehren(&mut self, name: &str, instanz: &str, jetzt: i64, dauer: i64) -> Result<bool, String> {
        match self {
            Ablage::Maria(m) => m.fuehren(name, instanz, jetzt, dauer).await,
            _ => Ok(true),
        }
    }

    /// Erreichbar (für `/ready`).
    pub async fn bereit(&mut self) -> bool {
        self.stand().await.is_ok()
    }
}

fn mysql(adresse: &str) -> String {
    adresse.replacen("mariadb://", "mysql://", 1)
}
