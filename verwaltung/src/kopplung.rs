//! Coupling with the Godot game server: WebSocket, bound locally only. The game server
//! first shows the secret (`{typ: "hallo", geheimnis}`), then sends JSON with `typ`.
use crate::app::Geteilt;
use crate::kern::konten_admin::Beitritt;
use crate::zeit::jetzt;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;

/// Longest message from the game server.
const MAX_NACHRICHT: usize = 320 * 1024;

pub fn router(app: Geteilt) -> Router {
    Router::new().route("/", get(annehmen)).with_state(app)
}

async fn annehmen(State(app): State<Geteilt>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(MAX_NACHRICHT).on_upgrade(move |s| leitung(app, s))
}

async fn leitung(app: Geteilt, mut ws: WebSocket) {
    let erste = tokio::time::timeout(Duration::from_secs(5), ws.recv()).await;
    let hallo: Value = match erste {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str(&t).unwrap_or_default(),
        _ => return,
    };
    let geheimnis = hallo["geheimnis"].as_str().unwrap_or("");
    if hallo["typ"] != "hallo" || !crate::geheim::gleich(geheimnis, &app.konfig.geheimnis) {
        tracing::warn!("Kopplung: falsches Geheimnis, getrennt");
        return;
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    gekoppelt(&app, tx.clone()).await;
    let (mut senden, mut empfangen) = ws.split();
    let schreiber = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if senden.send(Message::Text(m.to_string().into())).await.is_err() {
                break;
            }
        }
    });
    while let Some(Ok(m)) = empfangen.next().await {
        if let Message::Text(t) = m {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                // Sessions and bans may come from another instance.
                app.abgleichen().await;
                if let Some(antwort) = bearbeiten(&app, &v) {
                    let _ = tx.send(antwort);
                }
                app.barriere().await;
            }
        }
    }
    schreiber.abort();
    getrennt(&app);
}

/// Remember the link, store the coupling for the other instances, send the settings.
async fn gekoppelt(app: &Geteilt, tx: tokio::sync::mpsc::UnboundedSender<Value>) {
    *app.spiel.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx.clone());
    app.abgleichen().await;
    let instanz = app.konfig.instanz.clone();
    app.mit(|k| {
        k.kopplung_setzen(Some(&instanz));
        k.messwerte.verbunden = true;
        k.protokollieren("start", "Spielserver verbunden", "", jetzt());
    });
    let werte = app.werte_fuer_spiel();
    let _ = tx.send(json!({"typ": "einstellungen", "werte": werte}));
    for an in app.companion.anmeldungen() {
        let _ = tx.send(an);
    }
}

fn getrennt(app: &Geteilt) {
    *app.spiel.lock().unwrap_or_else(|e| e.into_inner()) = None;
    app.companion.alle_weg();
    app.mit(|k| {
        k.kopplung_setzen(None);
        k.messwerte.verbunden = false;
        k.online.clear();
        k.protokollieren("ausfall", "Verbindung zum Spielserver getrennt", "", jetzt());
    });
}

/// Forward jobs from other instances to the game server (coupled instance only).
pub async fn auftraege(app: Geteilt) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if app.spiel.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            continue;
        }
        app.abgleichen().await;
        for msg in app.mit(|k| k.auftraege_nehmen()) {
            app.an_spiel(msg);
        }
    }
}

/// A message from the game server; returns the answer if one is needed.
pub fn bearbeiten(app: &Geteilt, v: &Value) -> Option<Value> {
    let t = jetzt();
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    match v["typ"].as_str().unwrap_or("") {
        "token_pruefen" => Some(token(app, v)),
        "companion_nachricht" => {
            app.companion.verteilen(&text("konto"), v["verbindung"].as_u64().unwrap_or(0), &v["nachricht"]);
            None
        }
        "ereignis" => {
            let (art, konto) = (text("art"), text("konto"));
            app.mit(|k| {
                match art.as_str() {
                    "beitritt" => k.online_setzen(&konto, true, t),
                    "verlassen" => k.online_setzen(&konto, false, t),
                    _ => {}
                }
                k.protokollieren(&art, &text("text"), &konto, t);
            });
            None
        }
        "messwerte" => {
            app.mit(|k| k.messwerte_nehmen(v, t));
            None
        }
        "chat" => {
            let id = app.mit(|k| k.chat_ablegen(&text("konto"), &text("name"), &text("text"), t));
            Some(json!({"typ": "chat_id", "anfrage": v["anfrage"], "id": id}))
        }
        _ => None,
    }
}

fn token(app: &Geteilt, v: &Value) -> Value {
    let t = jetzt();
    let token = v["token"].as_str().unwrap_or("");
    match app.mit(|k| app.quelle.beitritt(k, token, t)) {
        Beitritt::Ja { konto, nick } => {
            let stumm = app.mit(|k| k.konten.get(&konto).map_or(0, |a| a.stumm_bis));
            json!({"typ": "token_ok", "anfrage": v["anfrage"], "konto": konto, "nick": nick, "stumm_bis": stumm})
        }
        Beitritt::Nein(grund) => json!({"typ": "token_falsch", "anfrage": v["anfrage"], "grund": grund}),
    }
}
