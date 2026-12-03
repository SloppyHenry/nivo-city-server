//! Gemeinsame Hilfen: Dienst im Speicher starten, HTTP mit Cookie und CSRF.
#![allow(dead_code)]
use npv_verwaltung::app::Geteilt;
use npv_verwaltung::konfig::Konfig;
use serde_json::{json, Value};
use std::net::SocketAddr;

pub struct Dienst {
    pub app: Geteilt,
    pub web: SocketAddr,
    pub kopplung: SocketAddr,
    pub http: reqwest::Client,
    pub cookie: String,
    pub csrf: String,
    pub daten: std::path::PathBuf,
}

pub async fn starten() -> Dienst {
    let daten = std::env::temp_dir().join(format!("npv_e2e_{}", npv_verwaltung::geheim::zufall_hex(4)));
    mit_konfig(Konfig::test(daten)).await
}

pub async fn mit_konfig(k: Konfig) -> Dienst {
    let daten = k.daten.clone();
    let (app, web, kopplung) = npv_verwaltung::start::starten(k).await.unwrap();
    Dienst { app, web, kopplung, http: reqwest::Client::new(), cookie: String::new(), csrf: String::new(), daten }
}

impl Dienst {
    pub fn url(&self, pfad: &str) -> String {
        format!("http://{}{pfad}", self.web)
    }

    pub async fn get(&self, pfad: &str) -> (u16, Value) {
        let r = self.http.get(self.url(pfad)).header("cookie", &self.cookie).send().await.unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }

    pub async fn post(&self, pfad: &str, body: Value) -> (u16, Value) {
        let r = self
            .http
            .post(self.url(pfad))
            .header("cookie", &self.cookie)
            .header("x-csrf", &self.csrf)
            .json(&body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }

    /// Erster Betreiber über den Einrichtungscode, dann angemeldet.
    pub async fn als_betreiber(&mut self) {
        let code = self.app.mit(|k| k.einrichtung.clone()).expect("Code");
        let (s, _) =
            self.post("/api/admin/einrichten", json!({"code": code, "name": "Chef", "passwort": "geheim12345"})).await;
        assert_eq!(s, 200);
        self.anmelden("Chef", "geheim12345").await;
    }

    pub async fn anmelden(&mut self, name: &str, pw: &str) -> reqwest::Response {
        let r = self
            .http
            .post(self.url("/api/admin/anmelden"))
            .json(&json!({"name": name, "passwort": pw}))
            .send()
            .await
            .unwrap();
        if let Some(c) = r.headers().get("set-cookie") {
            let c = c.to_str().unwrap().to_string();
            self.cookie = c.split(';').next().unwrap().to_string();
            let (_, ich) = self.get("/api/admin/ich").await;
            self.csrf = ich["csrf"].as_str().unwrap_or("").to_string();
        }
        r
    }
}
