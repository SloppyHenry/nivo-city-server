//! Spiel-API: Die Anmeldemaske des Spiels spricht hierüber (HTTPS) mit dem Dienst.
use super::{ok, Adresse, Antwort, Problem};
use crate::anmeldequelle::Anfrage;
use crate::app::Geteilt;
use crate::kern::Fehler;
use crate::zeit::jetzt;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/info", get(info))
        .route("/registrieren", post(registrieren))
        .route("/anmelden", post(anmelden))
        .route("/abmelden", post(abmelden))
        .route("/bestaetigen", post(bestaetigen))
        .route("/code_neu", post(code_neu))
        .route("/vergessen", post(vergessen))
        .route("/passwort_neu", post(passwort_neu))
}

/// Höchstens 5 Registrierungen bzw. Code-Anfragen je Adresse, danach wachsende Pause.
fn bremsen(app: &Geteilt, art: &str, ip: &str) -> Result<(), Problem> {
    let schluessel = format!("{art}:{ip}");
    let warten = app.mit(|k| {
        let w = k.bremse.warten(&schluessel, jetzt());
        if w == 0 {
            k.bremse.fehler(&schluessel, jetzt());
        }
        w
    });
    if warten > 0 {
        return Err(Problem(StatusCode::TOO_MANY_REQUESTS, Fehler::neu("", format!("Bitte {warten} s warten."))));
    }
    Ok(())
}

async fn info(State(app): State<Geteilt>) -> Antwort {
    Ok(Json(app.mit(|k| json!({"registrierung": k.einstellungen.text("registrierung"), "mail": k.mail_moeglich(), "name": k.einstellungen.text("name"), "anmeldung": app.quelle.art(), "koordinator": app.quelle.koordinator().map(|q| q.url.clone())}))))
}

#[derive(Deserialize)]
struct Registrieren {
    nick: String,
    email: String,
    passwort: String,
    #[serde(default)]
    einladung: String,
    #[serde(default)]
    bleiben: bool,
}

async fn registrieren(State(app): State<Geteilt>, Adresse(ip): Adresse, Json(r): Json<Registrieren>) -> Antwort {
    bremsen(&app, "reg", &ip)?;
    if let Some(ko) = app.quelle.koordinator() {
        return Err(Fehler::neu("nick", format!("Registrierung über den Koordinator: {}", ko.url)).into());
    }
    let (a, mail) = app.mit(|k| k.registrieren(&r.nick, &r.email, &r.passwort, &r.einladung, r.bleiben, jetzt()))?;
    if let Some((an, nick, code)) = mail {
        crate::mail::code_senden(app.clone(), an, nick, code, "bestaetigung");
    }
    Ok(Json(json!(a)))
}

#[derive(Deserialize)]
struct Anmelden {
    kennung: String,
    passwort: String,
    #[serde(default)]
    bleiben: bool,
}

async fn anmelden(State(app): State<Geteilt>, Adresse(ip): Adresse, Json(a): Json<Anmelden>) -> Antwort {
    let anfrage = Anfrage { kennung: &a.kennung, passwort: &a.passwort, bleiben: a.bleiben, adresse: &ip };
    let a = app.mit(|k| app.quelle.anmelden(k, &anfrage, jetzt()))?;
    Ok(Json(json!(a)))
}

#[derive(Deserialize)]
struct Sitzung {
    sitzung: String,
    #[serde(default)]
    code: String,
}

async fn abmelden(State(app): State<Geteilt>, Json(s): Json<Sitzung>) -> Antwort {
    app.mit(|k| k.abmelden(&s.sitzung));
    ok()
}

async fn bestaetigen(State(app): State<Geteilt>, Json(s): Json<Sitzung>) -> Antwort {
    app.mit(|k| k.bestaetigen(&s.sitzung, &s.code, jetzt()))?;
    ok()
}

async fn code_neu(State(app): State<Geteilt>, Adresse(ip): Adresse, Json(s): Json<Sitzung>) -> Antwort {
    bremsen(&app, "code", &ip)?;
    let mail = app.mit(|k| {
        let id = k.sitzung_konto(&s.sitzung, jetzt())?.id.clone();
        k.code_erzeugen("bestaetigung", &id, jetzt())
    });
    if let Some((an, nick, code)) = mail {
        crate::mail::code_senden(app.clone(), an, nick, code, "bestaetigung");
    }
    ok()
}

#[derive(Deserialize)]
struct Vergessen {
    kennung: String,
}

/// Antwortet immer gleich, damit niemand erfährt, ob es das Konto gibt.
async fn vergessen(State(app): State<Geteilt>, Adresse(ip): Adresse, Json(v): Json<Vergessen>) -> Antwort {
    bremsen(&app, "code", &ip)?;
    if let Some((an, nick, code)) =
        app.mit(|k| if k.mail_moeglich() { k.passwort_vergessen(&v.kennung, jetzt()) } else { None })
    {
        crate::mail::code_senden(app.clone(), an, nick, code, "passwort");
    }
    ok()
}

#[derive(Deserialize)]
struct PasswortNeu {
    kennung: String,
    code: String,
    passwort: String,
}

async fn passwort_neu(State(app): State<Geteilt>, Json(p): Json<PasswortNeu>) -> Antwort {
    app.mit(|k| k.passwort_neu(&p.kennung, &p.code, &p.passwort, jetzt()))?;
    app.mit(|k| {
        k.protokollieren(
            "anmeldung",
            &format!("Neues Passwort gesetzt: {}", crate::regeln::reiner_text(&p.kennung, 40)),
            "",
            jetzt(),
        )
    });
    ok()
}
