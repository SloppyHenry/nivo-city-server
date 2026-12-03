//! Verwaltungs-API über HTTP: Einrichtung, Cookie, CSRF, Rollen, Einstellungen, Konten.
mod hilfe;
use serde_json::json;

#[tokio::test]
async fn einrichtung_cookie_und_csrf() {
    let mut d = hilfe::starten().await;
    let (_, s) = d.get("/api/admin/status").await;
    assert_eq!(s["eingerichtet"], false);
    let (st, _) = d.get("/api/admin/uebersicht").await;
    assert_eq!(st, 401);
    let code = d.app.mit(|k| k.einrichtung.clone()).unwrap();
    d.post("/api/admin/einrichten", json!({"code": code, "name": "Chef", "passwort": "geheim12345"})).await;
    let r = d.anmelden("Chef", "geheim12345").await;
    let c = r.headers().get("set-cookie").unwrap().to_str().unwrap().to_string();
    assert!(c.contains("HttpOnly") && c.contains("SameSite=Strict"));
    assert!(!c.contains("Secure"), "über 127.0.0.1 ohne Secure");
    assert!(r.headers().get("content-security-policy").is_some());
    let (st, _) = d.get("/api/admin/uebersicht").await;
    assert_eq!(st, 200);
    let csrf = std::mem::take(&mut d.csrf);
    let (st, _) = d.post("/api/admin/einstellungen", json!({"name": "X"})).await;
    assert_eq!(st, 403, "ohne CSRF abgelehnt");
    d.csrf = csrf;
    let (st, v) = d.post("/api/admin/einstellungen", json!({"name": "Nachtstadt", "port": 25000})).await;
    assert_eq!(st, 200);
    assert_eq!(v["neustart"], json!(["port"]));
    let datei = std::fs::read_to_string(d.daten.join("server/einstellungen.json")).unwrap();
    assert!(datei.contains("Nachtstadt"));
    let (st, _) = d.post("/api/admin/einstellungen", json!({"max_spieler": 999})).await;
    assert_eq!(st, 400);
}

#[tokio::test]
async fn bremse_und_falsches_passwort() {
    let mut d = hilfe::starten().await;
    d.als_betreiber().await;
    let mut letzte = String::new();
    for _ in 0..6 {
        let r = d
            .http
            .post(d.url("/api/admin/anmelden"))
            .json(&json!({"name": "Chef", "passwort": "falsch12345"}))
            .send()
            .await
            .unwrap();
        letzte = r.text().await.unwrap();
    }
    assert!(letzte.contains("warten"), "{letzte}");
}

#[tokio::test]
async fn rollen_werden_geprueft() {
    let mut d = hilfe::starten().await;
    d.als_betreiber().await;
    let (_, v) = d.post("/api/admin/verwalter", json!({"name": "Mia", "rolle": "moderator"})).await;
    let pw = v["einmalpasswort"].as_str().unwrap().to_string();
    d.anmelden("Mia", &pw).await;
    let (st, _) = d.get("/api/admin/uebersicht").await;
    assert_eq!(st, 403, "erst Passwort wechseln");
    let (st, _) = d.post("/api/admin/passwort", json!({"alt": pw, "neu": "miaspasswort1"})).await;
    assert_eq!(st, 200);
    let (st, _) = d.post("/api/admin/einstellungen", json!({"name": "X"})).await;
    assert_eq!(st, 403, "Moderator darf nicht einstellen");
    let (st, _) = d.get("/api/admin/verwalter").await;
    assert_eq!(st, 403);
    let (st, _) = d.get("/api/admin/protokoll").await;
    assert_eq!(st, 200);
}

#[tokio::test]
async fn spiel_api_und_benutzerverwaltung() {
    let mut d = hilfe::starten().await;
    d.als_betreiber().await;
    let (_, info) = d.get("/api/spiel/info").await;
    assert_eq!(info["registrierung"], "einladung");
    let (_, e) = d.post("/api/admin/einladungen", json!({})).await;
    let code = e["code"].as_str().unwrap();
    let reg = json!({"nick": "Anna", "email": "anna@example.org", "passwort": "geheim12345", "einladung": code});
    let (st, a) = d.post("/api/spiel/registrieren", reg).await;
    assert_eq!(st, 200, "{a}");
    let (_, liste) = d.get("/api/admin/konten").await;
    let id = liste["konten"][0]["id"].as_str().unwrap().to_string();
    assert!(liste["konten"][0].get("passwort").is_none(), "kein Hash in der Liste");
    let (st, _) = d.post(&format!("/api/admin/konten/{id}/sperren"), json!({"minuten": 60, "grund": "Test"})).await;
    assert_eq!(st, 200);
    let (st, f) = d.post("/api/spiel/anmelden", json!({"kennung": "Anna", "passwort": "geheim12345"})).await;
    assert_eq!(st, 400);
    assert!(f["text"].as_str().unwrap().contains("gesperrt"));
    d.post(&format!("/api/admin/konten/{id}/entsperren"), json!({})).await;
    let (_, pc) = d.post(&format!("/api/admin/konten/{id}/passwortcode"), json!({})).await;
    let neu = json!({"kennung": "anna", "code": pc["code"], "passwort": "anderes12345"});
    assert_eq!(d.post("/api/spiel/passwort_neu", neu).await.0, 200);
    assert_eq!(d.post("/api/spiel/anmelden", json!({"kennung": "Anna", "passwort": "anderes12345"})).await.0, 200);
    let (_, p) = d.get("/api/admin/protokoll?art=admin").await;
    assert!(p["eintraege"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["text"].as_str().unwrap().contains("gesperrt") || e["text"].as_str().unwrap().contains("sperre")));
}
