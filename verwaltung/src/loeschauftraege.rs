//! Account deletions requested by players on the website. The coordinator lists them in
//! the answer to our report (`loeschen`: central account IDs); we delete the account here,
//! tell the game server to drop the player's character, and confirm with `geloescht` in the
//! next report. Deleting twice is harmless, so a confirmation lost in a restart only means
//! the coordinator asks again.
use crate::app::Geteilt;
use crate::koordinator::konto_id;
use serde_json::{json, Value};
use std::sync::Mutex;

/// Done but not yet confirmed to the coordinator.
static ERLEDIGT: Mutex<Vec<i64>> = Mutex::new(Vec::new());

/// Adds the confirmations to a report.
pub fn anhaengen(meldung: &mut Value) {
    let e = ERLEDIGT.lock().unwrap_or_else(|e| e.into_inner());
    if !e.is_empty() {
        meldung["geloescht"] = json!(*e);
    }
}

/// The report went through: confirmations sent with it are done, new jobs get carried out.
pub fn nach_meldung(app: &Geteilt, gesendet: &Value, antwort: &Value) {
    let bestaetigt: Vec<i64> =
        gesendet["geloescht"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    let mut e = ERLEDIGT.lock().unwrap_or_else(|e| e.into_inner());
    e.retain(|id| !bestaetigt.contains(id));
    for id in antwort["loeschen"].as_array().into_iter().flatten().filter_map(Value::as_i64).take(500) {
        if !e.contains(&id) && ausfuehren(app, id) {
            e.push(id);
        }
    }
}

/// Deletes the account and the character; false if the game server could not be told.
fn ausfuehren(app: &Geteilt, id: i64) -> bool {
    let konto = konto_id(id);
    let t = crate::zeit::jetzt();
    if !app.an_spiel(json!({"typ": "konto_loeschen", "konto": konto})) {
        return false;
    }
    app.mit(|k| {
        // Unknown here (never joined or already deleted): nothing to do.
        let _ = k.konto_loeschen(&konto, "Spieler (Website)", t);
    });
    tracing::info!("Konto {konto} auf Wunsch des Spielers gelöscht");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bestaetigungen_werden_angehaengt_und_abgeraeumt() {
        ERLEDIGT.lock().unwrap().extend([3, 4]);
        let mut m = json!({});
        anhaengen(&mut m);
        assert_eq!(m["geloescht"], json!([3, 4]));
        ERLEDIGT.lock().unwrap().retain(|id| !m["geloescht"].as_array().unwrap().contains(&json!(id)));
        assert!(ERLEDIGT.lock().unwrap().is_empty());
    }
}
