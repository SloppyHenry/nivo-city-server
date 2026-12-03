//! Übersicht, Einstellungen, Neustart, Nachricht an alle, Protokoll, Einladungen, Testmail.
use super::{ok, problem, Antwort, Verwaltung};
use crate::app::Geteilt;
use crate::kern::einstellungen::ALLE;
use crate::kern::protokoll::Filter;
use crate::kern::verwalter::Recht;
use crate::zeit::jetzt;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/uebersicht", get(uebersicht))
        .route("/einstellungen", get(einstellungen).post(einstellen))
        .route("/neustart", post(neustart))
        .route("/rundruf", post(rundruf))
        .route("/protokoll", get(protokoll))
        .route("/einladungen", get(einladungen).post(einladung_neu))
        .route("/einladungen/{kennung}/widerrufen", post(widerrufen))
        .route("/mail/test", post(testmail))
}

async fn uebersicht(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    let speicher = ordner_groesse(&app.konfig.daten);
    let mut out = app.mit(|k| {
        json!({
            "konten": k.konten.len(),
            "online": k.online.keys().filter_map(|id| k.konten.get(id).map(|a| a.nick.clone())).collect::<Vec<_>>(),
            "messwerte": k.messwerte,
            "name": k.einstellungen.text("name"),
            "max_spieler": k.einstellungen.zahl("max_spieler"),
            "letzte_fehler": k.protokoll_suchen(&Filter { art: "fehler,ausfall".into(), anzahl: 5, ..Default::default() }),
        })
    });
    out["speicher"] = json!(speicher);
    out["zweifaktor_fehlt"] = json!(v.verwalter.totp.is_empty());
    Ok(Json(out))
}

fn ordner_groesse(p: &std::path::Path) -> u64 {
    let Ok(eintraege) = std::fs::read_dir(p) else { return 0 };
    eintraege
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => ordner_groesse(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

async fn einstellungen(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Sehen)?;
    let werte = app.mit(|k| k.einstellungen.sicht());
    Ok(Json(json!({"beschreibung": ALLE, "werte": werte})))
}

async fn einstellen(State(app): State<Geteilt>, v: Verwaltung, Json(mut neu): Json<Map<String, Value>>) -> Antwort {
    let smtp = neu.keys().any(|k| k.starts_with("smtp_"));
    v.darf(if smtp { Recht::Betreiben } else { Recht::Verwalten })?;
    if let Some(Value::String(pw)) = neu.get("smtp_passwort") {
        let wert =
            if pw.is_empty() { String::new() } else { crate::geheim::verschluesseln(&app.konfig.schluessel, pw) };
        neu.insert("smtp_passwort".into(), Value::String(wert));
    }
    let neustart = app.mit(|k| k.einstellen(&neu, v.name(), jetzt()))?;
    app.einstellungen_schreiben();
    let werte = app.mit(|k| k.einstellungen.fuer_spiel());
    app.an_spiel(json!({"typ": "einstellungen", "werte": werte}));
    Ok(Json(json!({"ok": true, "neustart": neustart})))
}

async fn neustart(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Verwalten)?;
    if !app.an_spiel(json!({"typ": "neustart"})) {
        return Err(problem(StatusCode::CONFLICT, "Der Spielserver ist nicht verbunden."));
    }
    app.mit(|k| k.protokollieren("admin", &format!("{}: Neustart des Spielservers", v.name()), "", jetzt()));
    ok()
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

async fn rundruf(State(app): State<Geteilt>, v: Verwaltung, Json(t): Json<Text>) -> Antwort {
    v.darf(Recht::Moderieren)?;
    let text = crate::regeln::reiner_text(&t.text, 200);
    if text.is_empty() || !app.an_spiel(json!({"typ": "nachricht_an_alle", "text": text})) {
        return Err(problem(StatusCode::CONFLICT, "Leer oder Spielserver nicht verbunden."));
    }
    app.mit(|k| k.protokollieren("chat_mod", &format!("{}: an alle: {text}", v.name()), "", jetzt()));
    ok()
}

async fn protokoll(State(app): State<Geteilt>, _v: Verwaltung, Query(f): Query<Filter>) -> Antwort {
    Ok(Json(json!({"eintraege": app.mit(|k| k.protokoll_suchen(&f))})))
}

async fn einladungen(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Verwalten)?;
    Ok(Json(json!({"einladungen": app.mit(|k| k.einladungen_sicht())})))
}

async fn einladung_neu(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Verwalten)?;
    let code = app.mit(|k| k.einladung_erzeugen(v.name(), jetzt()));
    Ok(Json(json!({"code": code})))
}

async fn widerrufen(State(app): State<Geteilt>, v: Verwaltung, Path(kennung): Path<String>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    if !app.mit(|k| k.einladung_widerrufen(&kennung, v.name(), jetzt())) {
        return Err(problem(StatusCode::NOT_FOUND, "Unbekannte Einladung"));
    }
    ok()
}

#[derive(Deserialize)]
struct An {
    an: String,
}

async fn testmail(State(app): State<Geteilt>, v: Verwaltung, Json(a): Json<An>) -> Antwort {
    v.darf(Recht::Betreiben)?;
    let z =
        crate::mail::zugang(&app).ok_or_else(|| problem(StatusCode::BAD_REQUEST, "Kein SMTP-Zugang eingetragen."))?;
    let name = app.mit(|k| k.einstellungen.text("name"));
    let ergebnis = crate::mail::senden(
        &z,
        a.an.trim(),
        &format!("{name}: Testmail"),
        "Diese Testmail kommt aus der Server-Verwaltung.\n",
    )
    .await;
    let text = match &ergebnis {
        Ok(()) => format!("Testmail an {} gesendet", a.an.trim()),
        Err(e) => format!("Testmail fehlgeschlagen: {e}"),
    };
    app.mit(|k| {
        k.protokollieren(
            if ergebnis.is_ok() { "admin" } else { "fehler" },
            &format!("{}: {text}", v.name()),
            "",
            jetzt(),
        )
    });
    ergebnis.map_err(|e| problem(StatusCode::BAD_GATEWAY, &e))?;
    ok()
}
