//! Ablage in MariaDB über sqlx (Migrationen unter `migrations/`).
use crate::kern::{Aenderung, ChatZeile, Eintrag};
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};
use sqlx::Row;

pub struct MariaAblage {
    pool: MySqlPool,
}

fn fehler(e: impl std::fmt::Display) -> String {
    format!("MariaDB: {e}")
}

impl MariaAblage {
    pub async fn oeffnen(url: &str) -> Result<MariaAblage, String> {
        let pool = MySqlPoolOptions::new().max_connections(4).connect(url).await.map_err(fehler)?;
        sqlx::migrate!("./migrations").run(&pool).await.map_err(fehler)?;
        Ok(MariaAblage { pool })
    }

    pub async fn laden(&self) -> Result<super::Bestand, String> {
        let zeilen = sqlx::query("SELECT art, id, daten FROM saetze").fetch_all(&self.pool).await.map_err(fehler)?;
        let saetze = zeilen
            .iter()
            .filter_map(|r| {
                let daten: String = r.get("daten");
                Some((r.get("art"), r.get("id"), serde_json::from_str(&daten).ok()?))
            })
            .collect();
        let p = sqlx::query("SELECT zeit, art, text, konto FROM protokoll ORDER BY nr DESC LIMIT 20000")
            .fetch_all(&self.pool)
            .await
            .map_err(fehler)?;
        let mut protokoll: Vec<Eintrag> = p
            .iter()
            .map(|r| Eintrag { zeit: r.get("zeit"), art: r.get("art"), text: r.get("text"), konto: r.get("konto") })
            .collect();
        protokoll.reverse();
        let c = sqlx::query("SELECT id, zeit, konto, name, text FROM chat ORDER BY id")
            .fetch_all(&self.pool)
            .await
            .map_err(fehler)?;
        let chat = c
            .iter()
            .map(|r| ChatZeile {
                id: r.get::<i64, _>("id") as u64,
                zeit: r.get("zeit"),
                konto: r.get("konto"),
                name: r.get("name"),
                text: r.get("text"),
            })
            .collect();
        Ok((saetze, protokoll, chat))
    }

    pub async fn schreiben(&self, aenderungen: Vec<Aenderung>) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(fehler)?;
        for q in aenderungen.into_iter().flat_map(abfragen) {
            q.execute(&mut *tx).await.map_err(fehler)?;
        }
        tx.commit().await.map_err(fehler)
    }
}

type Abfrage = sqlx::query::Query<'static, sqlx::MySql, sqlx::mysql::MySqlArguments>;

/// SQL zu einer Änderung (Aufräumen braucht zwei Anweisungen).
fn abfragen(a: Aenderung) -> Vec<Abfrage> {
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
            .bind(z.name)
            .bind(z.text),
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
        let m = super::MariaAblage::oeffnen(&url).await.expect("Verbindung");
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
