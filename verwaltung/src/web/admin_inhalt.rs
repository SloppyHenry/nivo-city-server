//! Read along and delete chat; upload, activate and delete maps.
use super::{ok, problem, Antwort, Verwaltung};
use crate::app::Geteilt;
use crate::karten;
use crate::karten_inhalt::{passt, Inhalt};
use crate::kern::verwalter::Recht;
use crate::zeit::jetzt;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/chat", get(chat))
        .route("/chat/{id}/loeschen", post(chat_loeschen))
        .route(
            "/karten",
            get(karten_liste).post(hochladen).layer(DefaultBodyLimit::max(karten::MAX_BYTES * 4 / 3 + 64 * 1024)),
        )
        .route("/karten/{id}/aktiv", post(aktiv))
        .route("/karten/{id}/loeschen", post(karte_loeschen))
        .route("/karten/{id}/vorschau", get(karte_vorschau))
}

#[derive(Deserialize)]
struct Nach {
    #[serde(default)]
    nach: u64,
}

async fn chat(State(app): State<Geteilt>, _v: Verwaltung, Query(n): Query<Nach>) -> Antwort {
    let zeilen = app.mit(|k| {
        let t = jetzt();
        k.chat_seit(n.nach)
            .into_iter()
            .map(|z| json!({"zeile": z, "stumm": k.ist_stumm(&z.konto, t)}))
            .collect::<Vec<_>>()
    });
    Ok(Json(json!({"zeilen": zeilen})))
}

async fn chat_loeschen(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<u64>) -> Antwort {
    v.darf(Recht::Moderieren)?;
    if !app.mit(|k| k.chat_loeschen(id, v.name(), jetzt())) {
        return Err(problem(StatusCode::NOT_FOUND, "Nachricht unbekannt"));
    }
    app.an_spiel(json!({"typ": "chat_loeschen", "id": id}));
    ok()
}

fn kartenordner(app: &Geteilt) -> std::path::PathBuf {
    app.konfig.daten.join("karten")
}

async fn karten_liste(State(app): State<Geteilt>, _v: Verwaltung) -> Antwort {
    let (aktiv, laufend, kann) =
        app.mit(|k| (k.einstellungen.text("karte"), k.messwerte.karte.clone(), k.messwerte.kartenformat.clone()));
    Ok(Json(json!({"karten": karten::liste(&kartenordner(&app)), "aktiv": aktiv, "laufend": laufend, "kann": kann})))
}

/// Refuse a map the running game server can't load (only once it reported what it can).
fn spielserver_kann(app: &Geteilt, inhalt: Option<&Inhalt>) -> Result<(), super::Problem> {
    let kann = app.mit(|k| k.messwerte.kartenformat.clone());
    match (kann, inhalt) {
        (Some(kann), Some(i)) => passt(i, &kann).map_err(|e| problem(StatusCode::CONFLICT, &e)),
        _ => Ok(()),
    }
}

async fn hochladen(State(app): State<Geteilt>, v: Verwaltung, Json(b): Json<Value>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    let (id, dateien) = karten::entpacken(&b).map_err(|e| problem(StatusCode::BAD_REQUEST, &e))?;
    spielserver_kann(&app, Some(&karten::inhalt_der_dateien(&dateien)))?;
    karten::ablegen(&kartenordner(&app), &id, &dateien).map_err(|e| problem(StatusCode::INTERNAL_SERVER_ERROR, &e))?;
    app.mit(|k| k.protokollieren("admin", &format!("{}: Karte {id} hochgeladen", v.name()), "", jetzt()));
    Ok(Json(json!({"ok": true, "id": id})))
}

async fn aktiv(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    if !karten::liste(&kartenordner(&app)).iter().any(|k| k.id == id) {
        return Err(problem(StatusCode::NOT_FOUND, "Karte unbekannt"));
    }
    spielserver_kann(&app, karten::inhalt_von(&kartenordner(&app), &id).as_ref())?;
    let werte = json!({"karte": id});
    let neustart = app.mit(|k| k.einstellen(werte.as_object().expect("Objekt"), v.name(), jetzt()))?;
    app.einstellungen_schreiben();
    Ok(Json(json!({"ok": true, "neustart": neustart})))
}

async fn karte_loeschen(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    let gewaehlt = app.mit(|k| k.einstellungen.text("karte") == id || k.messwerte.karte == id);
    if gewaehlt || id == karten::EINGEBAUT {
        return Err(problem(StatusCode::CONFLICT, "Die aktive oder eingebaute Karte lässt sich nicht löschen."));
    }
    karten::loeschen(&kartenordner(&app), &id).map_err(|e| problem(StatusCode::BAD_REQUEST, &e))?;
    app.mit(|k| k.protokollieren("admin", &format!("{}: Karte {id} gelöscht", v.name()), "", jetzt()));
    ok()
}

async fn karte_vorschau(State(app): State<Geteilt>, _v: Verwaltung, Path(id): Path<String>) -> Response {
    if !karten::gueltige_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let pfad = kartenordner(&app).join(&id).join("vorschau.png");
    match std::fs::read(&pfad) {
        Ok(bytes) => ([(header::CONTENT_TYPE, "image/png")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
