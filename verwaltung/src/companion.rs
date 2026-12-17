//! Companion connections (the NivOS phone app, `docs/COMPANION.md`). The app opens a stream
//! `{"typ":"companion","token"}` on the iroh connection, is checked like a joining player and
//! then talks to the game server through the coupling: no avatar, no player slot. Whatever the
//! game server sends for an account goes to all of its companion connections; the PC gets the
//! same events directly from the game server.
use crate::app::Geteilt;
use crate::fern::rahmen::{json_schreiben, lesen, schreiben};
use crate::kern::konten_admin::Beitritt;
use crate::zeit::jetzt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;

/// Companion connections per account.
pub const MAX_JE_KONTO: usize = 4;
/// Longest request from an app in bytes.
const MAX_ANFRAGE: usize = 4096;
/// Messages waiting for a slow app before it is dropped.
const MAX_WARTEND: usize = 64;
/// Requests per second in the long run and at once.
const JE_SEKUNDE: f64 = 5.0;
const STOSS: f64 = 15.0;
/// Violations before the connection is closed.
const MAX_VERSTOESSE: u32 = 50;
/// How often token, bans and whitelist are checked again.
const PRUEF_TAKT: Duration = Duration::from_secs(30);
/// An app sends at least a `ping` in this time.
const STILLE: Duration = Duration::from_secs(90);
/// What an app may ask the game server. Same list as `ALLOWED` in the game's
/// `companion_desk.gd`; the game checks again.
const ERLAUBT: [&str; 26] = [
    "schicht_starten",
    "schicht_beenden",
    "kontakt_aendern",
    "handy_aendern",
    "geraet_aendern",
    "handy_status",
    "app_aendern",
    "nachricht_senden",
    "post_gelesen",
    "spieler_liste",
    "markt_holen",
    "auftrag_einstellen",
    "auftrag_aendern",
    // Mobility: charging, map, navigation, taxi.
    "laden_starten",
    "laden_beenden",
    "stadtplan_holen",
    "gebaeude_holen",
    "ort_holen",
    "navi_ziel",
    "taxi_angebot",
    "taxi_fahrt",
    // Inventory, apartment and property market.
    "gegenstand_aktion",
    "wohnung_holen",
    "wohnung_aendern",
    "wohnung_handeln",
    "immobilien_holen",
];

struct Eintrag {
    konto: String,
    nick: String,
    aus: mpsc::Sender<Value>,
}

/// All open companion connections of this instance.
#[derive(Default)]
pub struct Verteiler {
    stand: Mutex<(u64, HashMap<u64, Eintrag>)>,
}

impl Verteiler {
    fn sperre(&self) -> std::sync::MutexGuard<'_, (u64, HashMap<u64, Eintrag>)> {
        self.stand.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Registers a connection; `None` if the account already has too many.
    pub fn dazu(&self, konto: &str, nick: &str) -> Option<(u64, mpsc::Receiver<Value>)> {
        let mut s = self.sperre();
        if s.1.values().filter(|e| e.konto == konto).count() >= MAX_JE_KONTO {
            return None;
        }
        let (aus, ein) = mpsc::channel(MAX_WARTEND);
        s.0 += 1;
        let id = s.0;
        s.1.insert(id, Eintrag { konto: konto.into(), nick: nick.into(), aus });
        Some((id, ein))
    }

    /// Removes a connection; true if it was the account's last one.
    pub fn weg(&self, id: u64) -> bool {
        let mut s = self.sperre();
        let Some(e) = s.1.remove(&id) else { return false };
        !s.1.values().any(|x| x.konto == e.konto)
    }

    /// Delivers to connection `id` of `konto`, or to all of the account's with 0. A connection
    /// that does not keep up is dropped.
    pub fn verteilen(&self, konto: &str, id: u64, nachricht: &Value) {
        self.sperre().1.retain(|nummer, e| {
            let gemeint = e.konto == konto && (id == 0 || id == *nummer);
            !gemeint || e.aus.try_send(nachricht.clone()).is_ok()
        });
    }

    /// `companion_an` for every open connection (after the game server reconnects).
    pub fn anmeldungen(&self) -> Vec<Value> {
        self.sperre().1.iter().map(|(id, e)| an(&e.konto, &e.nick, *id)).collect()
    }

    /// Closes every connection (game server gone).
    pub fn alle_weg(&self) {
        self.sperre().1.clear();
    }
}

fn an(konto: &str, nick: &str, id: u64) -> Value {
    json!({"typ": "companion_an", "konto": konto, "nick": nick, "verbindung": id})
}

/// Token bucket of one connection.
struct Bremse {
    guthaben: f64,
    seit: Instant,
    verstoesse: u32,
}

impl Bremse {
    fn neu(jetzt: Instant) -> Bremse {
        Bremse { guthaben: STOSS, seit: jetzt, verstoesse: 0 }
    }

    fn nehmen(&mut self, jetzt: Instant) -> bool {
        let neu = jetzt.duration_since(self.seit).as_secs_f64() * JE_SEKUNDE;
        self.guthaben = (self.guthaben + neu).min(STOSS);
        self.seit = jetzt;
        if self.guthaben < 1.0 {
            self.verstoesse += 1;
            return false;
        }
        self.guthaben -= 1.0;
        true
    }
}

fn fehler(code: &str, text: &str, anfrage: &Value) -> Value {
    let mut f = json!({"typ": "fehler", "code": code, "text": text});
    if let Some(id) = anfrage["anfrage_id"].as_i64() {
        f["anfrage_id"] = json!(id);
    }
    f
}

/// What to do with a request of account `konto`.
#[derive(Debug, PartialEq)]
enum Weg {
    /// Answered here.
    Antwort(Value),
    /// For the game server, with the account as `spieler_id`.
    Spiel(Value),
}

fn einordnen(text: &[u8], konto: &str) -> Weg {
    let mut m: Value = serde_json::from_slice(text).unwrap_or_default();
    let typ = m["typ"].as_str().unwrap_or("").to_string();
    if !m.is_object() || m["anfrage_id"].as_i64().is_none() || text.len() > MAX_ANFRAGE {
        return Weg::Antwort(fehler("ungueltig", "Anfrage unbrauchbar", &m));
    }
    if typ == "ping" {
        return Weg::Antwort(json!({"typ": "pong", "anfrage_id": m["anfrage_id"], "spieler_id": konto}));
    }
    if !ERLAUBT.contains(&typ.as_str()) {
        return Weg::Antwort(fehler("verboten", "Das geht nur im Spiel", &m));
    }
    // Never trust the app's own claim about who it is.
    m["spieler_id"] = json!(konto);
    Weg::Spiel(m)
}

async fn pruefen(app: &Geteilt, token: &str) -> Result<(String, String), String> {
    app.abgleichen().await;
    let ergebnis = app.mit(|k| app.quelle.beitritt(k, token, jetzt()));
    app.barriere().await;
    match ergebnis {
        Beitritt::Ja { konto, nick } => Ok((konto, nick)),
        Beitritt::Nein(grund) => Err(grund),
    }
}

fn spiel_da(app: &Geteilt) -> bool {
    app.spiel.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// Serves one companion stream until either side closes.
pub async fn bedienen<W, R>(app: &Geteilt, kopf: &Value, mut s: W, r: R) -> std::io::Result<()>
where
    W: AsyncWrite + Unpin,
    R: AsyncRead + Unpin + Send + 'static,
{
    let token = kopf["token"].as_str().unwrap_or("").to_string();
    let (konto, nick) = match pruefen(app, &token).await {
        Ok(x) if spiel_da(app) => x,
        Ok(_) => return json_schreiben(&mut s, &json!({"ok": false, "text": "Der Spielserver ist gerade aus."})).await,
        Err(grund) => return json_schreiben(&mut s, &json!({"ok": false, "text": grund})).await,
    };
    let Some((id, ein)) = app.companion.dazu(&konto, &nick) else {
        return json_schreiben(&mut s, &json!({"ok": false, "text": "Zu viele Geräte verbunden."})).await;
    };
    let ergebnis = async {
        json_schreiben(&mut s, &json!({"ok": true, "konto": konto, "nick": nick})).await?;
        app.an_spiel(an(&konto, &nick, id));
        schleife(app, &token, &konto, id, &mut s, r, ein).await
    }
    .await;
    // A dropped app is no longer in the foreground; the game server also times it out.
    app.an_spiel(geschlossen(&konto, id));
    if app.companion.weg(id) {
        app.an_spiel(json!({"typ": "companion_ab", "konto": konto}));
    }
    ergebnis
}

fn geschlossen(konto: &str, id: u64) -> Value {
    let status = json!({"typ": "handy_status", "anfrage_id": 0, "spieler_id": konto, "offen": 0});
    json!({"typ": "companion_anfrage", "konto": konto, "verbindung": id, "nachricht": status})
}

/// One request of the app: `None` = close, otherwise what to answer right away.
fn eingang(app: &Geteilt, bremse: &mut Bremse, konto: &str, id: u64, text: &[u8]) -> Option<Option<Value>> {
    if !bremse.nehmen(Instant::now()) {
        let anfrage = serde_json::from_slice(text).unwrap_or_default();
        let zu_viele = fehler("zu_viele", "Zu viele Nachrichten", &anfrage);
        return (bremse.verstoesse <= MAX_VERSTOESSE).then_some(Some(zu_viele));
    }
    match einordnen(text, konto) {
        Weg::Antwort(a) => Some(Some(a)),
        Weg::Spiel(n) => {
            let umschlag = json!({"typ": "companion_anfrage", "konto": konto, "verbindung": id, "nachricht": n});
            app.an_spiel(umschlag).then_some(None)
        }
    }
}

async fn schleife<W, R>(
    app: &Geteilt,
    token: &str,
    konto: &str,
    id: u64,
    s: &mut W,
    mut r: R,
    mut aus: mpsc::Receiver<Value>,
) -> std::io::Result<()>
where
    W: AsyncWrite + Unpin,
    R: AsyncRead + Unpin + Send + 'static,
{
    // Reading frames must not be cancelled half way, so it has its own task.
    let (tx, mut ein) = mpsc::channel::<Vec<u8>>(8);
    let leser = tokio::spawn(async move {
        while let Ok(Some(rahmen)) = lesen(&mut r).await {
            if tx.send(rahmen).await.is_err() {
                break;
            }
        }
    });
    let mut bremse = Bremse::neu(Instant::now());
    let mut takt = tokio::time::interval(PRUEF_TAKT);
    takt.tick().await;
    let mut zuletzt = Instant::now();
    let ergebnis = loop {
        let schritt = tokio::select! {
            m = aus.recv() => m.map(Some),
            m = ein.recv() => m.and_then(|text| {
                zuletzt = Instant::now();
                eingang(app, &mut bremse, konto, id, &text)
            }),
            _ = takt.tick() => {
                (zuletzt.elapsed() <= STILLE && pruefen(app, token).await.is_ok()).then_some(None)
            }
        };
        // `None` ends the connection, `Some(None)` has nothing for the app.
        let Some(schreiben_an_app) = schritt else { break Ok(()) };
        if let Some(m) = schreiben_an_app {
            if let Err(e) = schreiben(s, m.to_string().as_bytes()).await {
                break Err(e);
            }
        }
    };
    leser.abort();
    ergebnis
}

#[cfg(test)]
mod tests;
