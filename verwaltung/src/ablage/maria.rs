//! Ablage in MariaDB über sqlx (Migrationen unter `migrations/`).
use crate::kern::{Aenderung, ChatZeile, Eintrag};
use crate::tresor::Tresor;
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};
use sqlx::Row;

pub struct MariaAblage {
    pool: MySqlPool,
    /// Lese-Verbindungen (`NPV_DB_LESEN`, z. B. eine Replik); sonst dieselben.
    lesen: MySqlPool,
    /// Chat-Namen und -Texte liegen verschlüsselt in der Datenbank.
    chat: Tresor,
}

fn fehler(e: impl std::fmt::Display) -> String {
    format!("MariaDB: {e}")
}

impl MariaAblage {
    /// Verbindet und führt die Migrationen aus (sqlx sperrt dabei, sie laufen genau einmal).
    pub async fn oeffnen(url: &str, lese_url: &str, chat: Tresor) -> Result<MariaAblage, String> {
        let pool = MySqlPoolOptions::new().max_connections(4).connect(url).await.map_err(fehler)?;
        sqlx::migrate!("./migrations").run(&pool).await.map_err(fehler)?;
        let lesen = if lese_url.is_empty() || lese_url == url {
            pool.clone()
        } else {
            MySqlPoolOptions::new().max_connections(4).connect(lese_url).await.map_err(fehler)?
        };
        let m = MariaAblage { pool, lesen, chat };
        m.chat_umschluesseln().await?;
        Ok(m)
    }

    /// Alte Chatzeilen im Klartext verschlüsselt neu schreiben (einmalig, idempotent).
    async fn chat_umschluesseln(&self) -> Result<(), String> {
        let alt = sqlx::query("SELECT id, name, text FROM chat WHERE text NOT LIKE 'e1:%' OR name NOT LIKE 'e1:%'")
            .fetch_all(&self.pool)
            .await
            .map_err(fehler)?;
        for r in &alt {
            let (name, text): (String, String) = (r.get("name"), r.get("text"));
            sqlx::query("UPDATE chat SET name = ?, text = ? WHERE id = ?")
                .bind(self.feld_zu(&name))
                .bind(self.feld_zu(&text))
                .bind(r.get::<i64, _>("id"))
                .execute(&self.pool)
                .await
                .map_err(fehler)?;
        }
        if !alt.is_empty() {
            tracing::info!(zeilen = alt.len(), "Chat in der Datenbank verschlüsselt");
        }
        Ok(())
    }

    /// Verschlüsseln, falls noch nicht geschehen.
    fn feld_zu(&self, wert: &str) -> String {
        if Tresor::ist_verschluesselt(wert) {
            return wert.to_string();
        }
        self.chat.text_zu(wert)
    }

    fn feld_auf(&self, wert: &str) -> String {
        self.chat.text_auf(wert).unwrap_or_else(|e| {
            tracing::warn!("Chatzeile nicht lesbar: {e}");
            String::new()
        })
    }

    pub async fn stand(&self) -> Result<i64, String> {
        sqlx::query_scalar("SELECT wert FROM stand WHERE id = 1").fetch_one(&self.pool).await.map_err(fehler)
    }

    pub async fn fuehren(&self, name: &str, instanz: &str, jetzt: i64, dauer: i64) -> Result<bool, String> {
        sqlx::query(
            "INSERT INTO fuehrung (name, instanz, bis) VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE \
             instanz = IF(bis < ? OR instanz = VALUES(instanz), VALUES(instanz), instanz), \
             bis = IF(instanz = VALUES(instanz), VALUES(bis), bis)",
        )
        .bind(name)
        .bind(instanz)
        .bind(jetzt + dauer)
        .bind(jetzt)
        .execute(&self.pool)
        .await
        .map_err(fehler)?;
        let wer: String = sqlx::query_scalar("SELECT instanz FROM fuehrung WHERE name = ?")
            .bind(name)
            .fetch_one(&self.pool)
            .await
            .map_err(fehler)?;
        Ok(wer == instanz)
    }

    pub async fn laden(&self) -> Result<super::Bestand, String> {
        let zeilen = sqlx::query("SELECT art, id, daten FROM saetze").fetch_all(&self.lesen).await.map_err(fehler)?;
        let saetze = zeilen
            .iter()
            .filter_map(|r| {
                let daten: String = r.get("daten");
                Some((r.get("art"), r.get("id"), serde_json::from_str(&daten).ok()?))
            })
            .collect();
        let p = sqlx::query("SELECT zeit, art, text, konto FROM protokoll ORDER BY nr DESC LIMIT 20000")
            .fetch_all(&self.lesen)
            .await
            .map_err(fehler)?;
        let mut protokoll: Vec<Eintrag> = p
            .iter()
            .map(|r| Eintrag { zeit: r.get("zeit"), art: r.get("art"), text: r.get("text"), konto: r.get("konto") })
            .collect();
        protokoll.reverse();
        let c = sqlx::query("SELECT id, zeit, konto, name, text FROM chat ORDER BY id")
            .fetch_all(&self.lesen)
            .await
            .map_err(fehler)?;
        let chat = c
            .iter()
            .map(|r| ChatZeile {
                id: r.get::<i64, _>("id") as u64,
                zeit: r.get("zeit"),
                konto: r.get("konto"),
                name: self.feld_auf(r.get("name")),
                text: self.feld_auf(r.get("text")),
            })
            .collect();
        Ok((saetze, protokoll, chat))
    }

    pub async fn schreiben(&self, aenderungen: Vec<Aenderung>) -> Result<i64, String> {
        let mut tx = self.pool.begin().await.map_err(fehler)?;
        for q in aenderungen.into_iter().flat_map(|a| abfragen(a, &self.chat)) {
            q.execute(&mut *tx).await.map_err(fehler)?;
        }
        sqlx::query("UPDATE stand SET wert = wert + 1 WHERE id = 1").execute(&mut *tx).await.map_err(fehler)?;
        let stand: i64 =
            sqlx::query_scalar("SELECT wert FROM stand WHERE id = 1").fetch_one(&mut *tx).await.map_err(fehler)?;
        tx.commit().await.map_err(fehler)?;
        Ok(stand)
    }
}

type Abfrage = sqlx::query::Query<'static, sqlx::MySql, sqlx::mysql::MySqlArguments>;

/// SQL zu einer Änderung (Aufräumen braucht zwei Anweisungen).
fn abfragen(a: Aenderung, chat: &Tresor) -> Vec<Abfrage> {
    let q = match a {
        Aenderung::Setzen { art, id, daten } => sqlx::query("REPLACE INTO saetze (art, id, daten) VALUES (?, ?, ?)")
            .bind(art)
            .bind(id)
            .bind(daten.to_string()),
        Aenderung::Loeschen { art, id } => {
            sqlx::query("DELETE FROM saetze WHERE art = ? AND id = ?").bind(art).bind(id)
        }
        Aenderung::Protokoll(e) => sqlx::query("INSERT INTO protokoll (zeit, art, text, konto) VALUES (?, ?, ?, ?)")
            .bind(e.zeit)
            .bind(e.art)
            .bind(e.text)
            .bind(e.konto),
        Aenderung::Chat(z) => sqlx::query("INSERT INTO chat (id, zeit, konto, name, text) VALUES (?, ?, ?, ?, ?)")
            .bind(z.id as i64)
            .bind(z.zeit)
            .bind(z.konto)
            .bind(chat.text_zu(&z.name))
            .bind(chat.text_zu(&z.text)),
        Aenderung::ChatWeg(id) => sqlx::query("DELETE FROM chat WHERE id = ?").bind(id as i64),
        Aenderung::Aufraeumen { protokoll_vor, chat_vor } => {
            return vec![
                sqlx::query("DELETE FROM protokoll WHERE zeit < ?").bind(protokoll_vor),
                sqlx::query("DELETE FROM chat WHERE zeit < ?").bind(chat_vor),
            ];
        }
    };
    vec![q]
}

#[cfg(test)]
mod tests {
    /// Läuft nur mit `NPV_TEST_DB=mysql://…` (sonst übersprungen).
    #[tokio::test]
    async fn rundlauf_mit_mariadb() {
        let Ok(url) = std::env::var("NPV_TEST_DB") else {
            eprintln!("übersprungen: NPV_TEST_DB nicht gesetzt");
            return;
        };
        let m = super::MariaAblage::oeffnen(&url, "", crate::tresor::Tresor::ableiten(&"s".repeat(32), "chat"))
            .await
            .expect("Verbindung");
        let id = crate::geheim::zufall_hex(4);
        m.schreiben(vec![crate::kern::Aenderung::Setzen {
            art: "test",
            id: id.clone(),
            daten: serde_json::json!({"a": 1}),
        }])
        .await
        .unwrap();
        let (saetze, _, _) = m.laden().await.unwrap();
        assert!(saetze.iter().any(|(a, i, _)| a == "test" && *i == id));
        m.schreiben(vec![crate::kern::Aenderung::Loeschen { art: "test", id }]).await.unwrap();
    }
}
