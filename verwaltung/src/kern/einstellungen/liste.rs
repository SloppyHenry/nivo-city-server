//! The table of all settings (key, group, title, form, default).
use super::{Beschreibung, Form, LISTENDIENST};
use serde_json::json;

/// Weather situations of the game, in its order.
pub const WETTERLAGEN: [&str; 10] =
    ["klar", "leicht_bewoelkt", "bedeckt", "nebel", "niesel", "regen", "sturm", "gewitter", "schnee", "schneesturm"];
const WETTER_JETZT: &[&str] = &[
    "automatisch",
    "klar",
    "leicht_bewoelkt",
    "bedeckt",
    "nebel",
    "niesel",
    "regen",
    "sturm",
    "gewitter",
    "schnee",
    "schneesturm",
];

macro_rules! e {
    ($k:literal, $g:literal, $t:literal, $f:expr, $s:expr, $n:literal, $sp:literal) => {
        Beschreibung {
            schluessel: $k,
            gruppe: $g,
            titel: $t,
            form: $f,
            standard: || json!($s),
            neustart: $n,
            spiel: $sp,
        }
    };
}

use Form::*;
pub const ALLE: &[Beschreibung] = &[
    e!("name", "server", "Servername", Text { max: 40 }, "Nivo City", false, true),
    e!("beschreibung", "server", "Beschreibung", Text { max: 200 }, "", false, true),
    e!("begruessung", "server", "Begrüßung", Text { max: 200 }, "Willkommen in Nivo City!", false, true),
    e!("port", "server", "Spiel-Port", Zahl { min: 1024, max: 65535 }, 24560, true, true),
    e!("max_spieler", "server", "Höchstzahl Spieler", Zahl { min: 1, max: 64 }, 16, false, true),
    e!("beitritt_passwort", "server", "Beitrittspasswort (leer = keins)", Text { max: 64 }, "", false, true),
    e!(
        "konten_url",
        "server",
        "Konten-Seite für Spieler (z. B. https://spiel.example.org/konto)",
        Text { max: 200 },
        "",
        false,
        true
    ),
    e!("karte", "server", "Karte", Text { max: 40 }, "neontal", true, true),
    e!(
        "verkehr_max_autos",
        "welt",
        "Höchstzahl KI-Autos (die Straßenlänge bestimmt die Zahl, höchstens so viele)",
        Zahl { min: 10, max: 1000 },
        400,
        true,
        true
    ),
    e!("taxi", "welt", "Taxis fahren", Schalter, true, false, true),
    e!("taxi_grundpreis", "welt", "Taxi: Grundpreis (Gelt)", Zahl { min: 0, max: 1000 }, 5, false, true),
    e!("taxi_meter_je_cr", "welt", "Taxi: Meter je Gelt", Zahl { min: 10, max: 5000 }, 250, false, true),
    e!("parken", "welt", "Autos parken am Straßenrand", Schalter, true, false, true),
    e!("parken_dichte", "welt", "Parken: Belegung der Stellplätze (%)", Zahl { min: 0, max: 100 }, 60, false, true),
    e!("laeden", "welt", "Läden und Automaten geöffnet", Schalter, true, false, true),
    e!("laeden_preis_prozent", "welt", "Läden: Preise (%)", Zahl { min: 10, max: 1000 }, 100, false, true),
    e!(
        "wetter_jahreszeit",
        "wetter",
        "Jahreszeit (Schnee gibt es nur im Winter)",
        Wahl { werte: &["fruehling", "sommer", "herbst", "winter"] },
        "winter",
        false,
        false
    ),
    e!(
        "wetter_haeufigkeit",
        "wetter",
        "Schlechtes Wetter",
        Wahl { werte: &["nie", "selten", "normal", "oft"] },
        "normal",
        false,
        false
    ),
    e!("wetter_klar", "wetter", "Klar", Schalter, true, false, false),
    e!("wetter_leicht_bewoelkt", "wetter", "Leicht bewölkt", Schalter, true, false, false),
    e!("wetter_bedeckt", "wetter", "Bedeckt", Schalter, true, false, false),
    e!("wetter_nebel", "wetter", "Nebel", Schalter, true, false, false),
    e!("wetter_niesel", "wetter", "Niesel", Schalter, true, false, false),
    e!("wetter_regen", "wetter", "Regen", Schalter, true, false, false),
    e!("wetter_sturm", "wetter", "Sturm", Schalter, true, false, false),
    e!("wetter_gewitter", "wetter", "Gewitter", Schalter, true, false, false),
    e!("wetter_schnee", "wetter", "Schnee", Schalter, true, false, false),
    e!("wetter_schneesturm", "wetter", "Schneesturm", Schalter, true, false, false),
    e!("wetter_jetzt", "wetter", "Wetter jetzt festlegen", Wahl { werte: WETTER_JETZT }, "automatisch", false, false),
    e!(
        "wetter_dauer",
        "wetter",
        "Festgelegtes Wetter hält",
        Wahl { werte: &["1 stunde", "3 stunden", "6 stunden", "bis auf widerruf"] },
        "bis auf widerruf",
        false,
        false
    ),
    // Order number of the last manual weather choice; the game applies each one once.
    e!("wetter_auftrag", "intern", "Wetterauftrag", Zahl { min: 0, max: i64::MAX }, 0, false, false),
    e!("oeffentlich", "liste", "In der Serverliste zeigen", Schalter, false, false, false),
    e!(
        "oeffentliche_adresse",
        "liste",
        "Adresse für Gäste (z. B. wss://spiel.example.org)",
        Text { max: 200 },
        "",
        false,
        false
    ),
    e!("listendienst", "liste", "Listendienst", Text { max: 200 }, LISTENDIENST, false, false),
    e!("registrierung", "zugang", "Registrierung", Wahl { werte: &["einladung", "offen"] }, "einladung", false, false),
    e!("whitelist", "zugang", "Nur Konten auf der Whitelist", Schalter, false, false, false),
    e!("email_bestaetigung", "zugang", "E-Mail-Bestätigung vor dem Spielen", Schalter, true, false, false),
    e!("chat", "chat", "Chat an", Schalter, true, false, true),
    e!(
        "chat_stunden",
        "chat",
        "Chat aufbewahren (Stunden, 0 = nicht speichern)",
        Zahl { min: 0, max: 8760 },
        168,
        false,
        false
    ),
    e!("chat_zeilen", "chat", "Chat höchstens (Zeilen)", Zahl { min: 100, max: 100000 }, 5000, false, false),
    e!("protokoll_tage", "protokoll", "Protokoll aufbewahren (Tage)", Zahl { min: 1, max: 365 }, 30, false, false),
    e!("smtp_host", "email", "SMTP-Server", Text { max: 200 }, "", false, false),
    e!("smtp_port", "email", "SMTP-Port", Zahl { min: 1, max: 65535 }, 587, false, false),
    e!(
        "smtp_sicherheit",
        "email",
        "Verschlüsselung",
        Wahl { werte: &["starttls", "tls", "keine"] },
        "starttls",
        false,
        false
    ),
    e!("smtp_benutzer", "email", "Benutzer", Text { max: 200 }, "", false, false),
    e!("smtp_passwort", "email", "Passwort", Geheim, "", false, false),
    e!("smtp_absender", "email", "Absender", Text { max: 200 }, "", false, false),
];
