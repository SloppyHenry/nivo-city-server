use super::konten_admin::Beitritt;
use super::*;
use serde_json::json;

const T: i64 = 1_800_000_000;

fn kern() -> Kern {
    let mut k = Kern::neu(Staerke::TEST);
    k.einstellen(json!({"registrierung": "offen"}).as_object().unwrap(), "test", T).unwrap();
    k
}

fn anna(k: &mut Kern) -> konten::Angemeldet {
    k.registrieren("Anna", "anna@example.org", "geheim12345", "", true, T).unwrap().0
}

#[test]
fn registrieren_und_anmelden() {
    let mut k = kern();
    let a = anna(&mut k);
    assert_eq!(a.konto.len(), 36, "UUID als Konto-ID");
    assert_eq!(k.registrieren("anna", "x@example.org", "geheim12345", "", true, T).unwrap_err().feld, "nick");
    assert_eq!(k.registrieren("Ben", "ANNA@example.org", "geheim12345", "", true, T).unwrap_err().feld, "email");
    assert!(k.anmelden("anna@example.org", "geheim12345", false, "1.2.3.4", T).is_ok());
    assert_eq!(k.anmelden("Anna", "falsch12345", false, "1.2.3.4", T).unwrap_err().text, konten::FALSCH);
    assert_eq!(k.anmelden("Niemand", "falsch12345", false, "1.2.3.4", T).unwrap_err().text, konten::FALSCH);
    assert!(matches!(k.beitritt(&a.sitzung, T), Beitritt::Ja { .. }));
    k.abmelden(&a.sitzung);
    assert!(matches!(k.beitritt(&a.sitzung, T), Beitritt::Nein(_)));
}

#[test]
fn bremse_nach_fehlversuchen() {
    let mut k = kern();
    anna(&mut k);
    for _ in 0..5 {
        let _ = k.anmelden("Anna", "falsch12345", false, "9.9.9.9", T);
    }
    let f = k.anmelden("Anna", "geheim12345", false, "9.9.9.9", T).unwrap_err();
    assert!(f.text.contains("warten"));
    assert!(k.anmelden("Anna", "geheim12345", false, "9.9.9.9", T + 2).is_ok());
}

#[test]
fn einladung_noetig_und_einmalig() {
    let mut k = Kern::neu(Staerke::TEST);
    let f = k.registrieren("Anna", "anna@example.org", "geheim12345", "", true, T).unwrap_err();
    assert_eq!(f.feld, "einladung");
    let code = k.einladung_erzeugen("chef", T);
    assert!(k.registrieren("Anna", "anna@example.org", "geheim12345", &code, true, T).is_ok());
    let f = k.registrieren("Ben", "ben@example.org", "geheim12345", &code, true, T).unwrap_err();
    assert_eq!(f.feld, "einladung");
    let c2 = k.einladung_erzeugen("chef", T + 1);
    let kennung = k.einladungen_sicht()[0].kennung.clone();
    assert!(k.einladung_widerrufen(&kennung, "chef", T));
    assert!(k.registrieren("Ben", "ben@example.org", "geheim12345", &c2, true, T).is_err());
}

#[test]
fn sperre_bann_und_whitelist() {
    let mut k = kern();
    let a = anna(&mut k);
    k.sperren(&a.konto, Some(T + 100), "Spam", "sperre", "chef", T).unwrap();
    assert!(k.anmelden("Anna", "geheim12345", false, "1", T).unwrap_err().text.contains("gesperrt"));
    let b = k.anmelden("Anna", "geheim12345", false, "1", T + 101).unwrap();
    assert!(matches!(k.beitritt(&b.sitzung, T + 101), Beitritt::Ja { .. }));
    k.sperren(&a.konto, Some(T), "", "bann", "chef", T + 102).unwrap();
    assert!(matches!(k.beitritt(&b.sitzung, T + 102), Beitritt::Nein(_)), "Bann beendet Sitzungen");
    assert!(k.anmelden("Anna", "geheim12345", false, "1", T + 9_999_999).unwrap_err().text.contains("gebannt"));
    k.entsperren(&a.konto, "chef", T).unwrap();
    k.einstellen(json!({"whitelist": true}).as_object().unwrap(), "chef", T).unwrap();
    let c = k.anmelden("Anna", "geheim12345", false, "1", T + 200).unwrap();
    assert!(matches!(k.beitritt(&c.sitzung, T + 200), Beitritt::Nein(t) if t.contains("eingetragen")));
    k.whitelist_setzen(&a.konto, true, "chef", T).unwrap();
    assert!(matches!(k.beitritt(&c.sitzung, T + 200), Beitritt::Ja { .. }));
}

#[test]
fn bestaetigung_und_passwort_vergessen() {
    let mut k = kern();
    k.einstellen(json!({"smtp_host": "127.0.0.1", "smtp_absender": "a@b.de"}).as_object().unwrap(), "x", T).unwrap();
    let (a, mail) = k.registrieren("Anna", "anna@example.org", "geheim12345", "", true, T).unwrap();
    let (an, _, code) = mail.expect("Code per Mail");
    assert_eq!(an, "anna@example.org");
    assert!(matches!(k.beitritt(&a.sitzung, T), Beitritt::Nein(t) if t.contains("bestätigen")));
    assert!(k.bestaetigen(&a.sitzung, "000000x", T).is_err());
    k.bestaetigen(&a.sitzung, &code, T).unwrap();
    assert!(matches!(k.beitritt(&a.sitzung, T), Beitritt::Ja { .. }));
    let (_, _, code) = k.passwort_vergessen("ANNA", T).unwrap();
    assert!(k.passwort_vergessen("niemand", T).is_none());
    assert!(k.passwort_neu("Anna", &code, "neuesgeheim1", T + 3600).is_err(), "abgelaufen");
    let (_, _, code) = k.passwort_vergessen("Anna", T).unwrap();
    k.passwort_neu("Anna", &code, "neuesgeheim1", T).unwrap();
    assert!(matches!(k.beitritt(&a.sitzung, T), Beitritt::Nein(_)), "alte Sitzungen verfallen");
    assert!(k.anmelden("Anna", "neuesgeheim1", false, "1", T).is_ok());
    assert!(k.passwort_neu("Anna", &code, "nochmal12345", T).is_err(), "Code nur einmal");
}

#[test]
fn code_hoechstens_fuenf_versuche() {
    let mut k = kern();
    let a = anna(&mut k);
    let code = k.passwort_code(&a.konto, "chef", T).unwrap();
    for _ in 0..5 {
        assert!(k.passwort_neu("Anna", "999999x", "neuesgeheim1", T).is_err());
    }
    assert!(k.passwort_neu("Anna", &code, "neuesgeheim1", T).is_err());
}

#[test]
fn umzug_aus_g1d_wird_argon() {
    let mut k = kern();
    let alt = json!({"salz": "c2FsdA==", "runden": 1, "hash": "VawEblbjCJ/sFpHCJUS2BflBhSFt3gRl5oudV8INrLxJypzM8Xm2RZkWZLOdd+8xfHG4RbHjC9UJESBB06GXgw=="});
    let konto = konten::Konto {
        id: "konto_0011223344556677".into(),
        nick: "Alt".into(),
        email: "alt@example.org".into(),
        passwort: alt,
        ..Default::default()
    };
    k.laden(vec![("konto".into(), konto.id.clone(), serde_json::to_value(&konto).unwrap())], vec![], vec![]);
    k.anmelden("Alt", "passwd", false, "1", T).unwrap();
    assert!(k.konten[&konto.id].passwort.as_str().unwrap().starts_with("$argon2id$"));
    assert!(k.anmelden("Alt", "passwd", false, "1", T).is_ok());
}

#[test]
fn einstellungen_pruefen_und_neustart() {
    let mut k = kern();
    let neu = k.einstellen(json!({"port": 25000, "max_spieler": 8}).as_object().unwrap(), "chef", T).unwrap();
    assert_eq!(neu, vec!["port".to_string()]);
    assert_eq!(k.einstellungen.zahl("max_spieler"), 8);
    assert!(k.einstellen(json!({"port": 80}).as_object().unwrap(), "chef", T).is_err());
    assert!(k.einstellen(json!({"gibtsnicht": 1}).as_object().unwrap(), "chef", T).is_err());
    assert!(k.einstellen(json!({"registrierung": "jeder"}).as_object().unwrap(), "chef", T).is_err());
    k.einstellen(json!({"smtp_passwort": "xyz"}).as_object().unwrap(), "chef", T).unwrap();
    assert_eq!(k.einstellungen.sicht()["smtp_passwort"], json!(true));
    assert!(!k.protokoll.iter().any(|e| e.text.contains("xyz")), "Geheimes nie im Protokoll");
    assert_eq!(k.einstellungen.fuer_spiel()["max_spieler"], json!(8));
}

#[test]
fn verwalter_einrichten_und_rollen() {
    let mut k = Kern::neu(Staerke::TEST);
    assert!(k.einrichten("Chef", "kurz", T).is_err(), "Mindestlänge");
    k.einrichten("Chef", "geheim12345", T).unwrap();
    assert!(k.einrichten("Zwei", "geheim12345", T).is_err(), "nur einmal");
    assert!(!k.einrichten_vorgegeben("Drei", "x", T).unwrap(), "Umgebung nur ohne Verwalter");
    let (token, s) = k.admin_anmelden("chef", "geheim12345", "", "1", T).unwrap();
    assert_eq!(s.name, "Chef");
    assert!(k.admin_sitzung(&token, T + 60).is_some());
    assert!(k.admin_sitzung(&token, T + 60 + verwalter::UNTAETIG + 1).is_none(), "Ablauf");
    assert!(k.verwalter_aendern("Chef", "moderator", false, "Chef", T).is_err(), "letzter Betreiber");
    let pw = k.verwalter_anlegen("Mia", "moderator", "Chef", T).unwrap();
    let (_, s) = k.admin_anmelden("Mia", &pw, "", "1", T).unwrap();
    assert!(k.verwalter[&"mia".to_string()].wechsel);
    assert_eq!(verwalter::rang(&k.verwalter["mia"].rolle), verwalter::Recht::Moderieren);
    assert!(k.verwalter_passwort(&s.name, &pw, "meinneues123", T).is_ok());
}

#[test]
fn einrichten_aus_umgebung() {
    let mut k = Kern::neu(Staerke::TEST);
    assert!(k.einrichten_vorgegeben("admin", "admin", T).unwrap());
    assert!(k.admin_anmelden("admin", "admin", "", "1", T).is_ok());
}

#[test]
fn zwei_faktor() {
    let mut k = Kern::neu(Staerke::TEST);
    k.einrichten("Chef", "geheim12345", T).unwrap();
    let (token, _) = k.admin_anmelden("Chef", "geheim12345", "", "1", T).unwrap();
    let (geheimnis, url) = k.totp_beginnen(&token).unwrap();
    assert!(url.starts_with("otpauth://totp/"));
    let jetzt = crate::zeit::jetzt();
    let t = totp_rs::TOTP::new(
        totp_rs::Algorithm::SHA1,
        6,
        1,
        30,
        totp_rs::Secret::Encoded(geheimnis).to_bytes().unwrap(),
        None,
        "x".into(),
    )
    .unwrap();
    let codes = k.totp_bestaetigen(&token, &t.generate(jetzt as u64), jetzt).unwrap();
    assert_eq!(codes.len(), 10);
    let f = k.admin_anmelden("Chef", "geheim12345", "", "1", T).unwrap_err();
    assert_eq!(f.feld, "code");
    assert!(k.admin_anmelden("Chef", "geheim12345", &t.generate(jetzt as u64), "1", T).is_ok());
    assert!(k.admin_anmelden("Chef", "geheim12345", &codes[0], "1", T).is_ok());
    assert!(k.admin_anmelden("Chef", "geheim12345", &codes[0], "1", T).is_err(), "Wiederherstellung einmal");
}

#[test]
fn protokoll_filter_und_chat_grenzen() {
    let mut k = kern();
    k.protokollieren("beitritt", "Anna kommt", "", T);
    k.protokollieren("fehler", "Absturz", "", T + 1);
    assert_eq!(k.protokoll_suchen(&protokoll::Filter { art: "fehler".into(), ..Default::default() }).len(), 1);
    assert_eq!(
        k.protokoll_suchen(&protokoll::Filter { text: "anna".into(), ..Default::default() })[0].text,
        "Anna kommt"
    );
    k.einstellen(json!({"chat_zeilen": 100}).as_object().unwrap(), "x", T).unwrap();
    for i in 0..120 {
        k.chat_ablegen("konto_x", "Anna", &format!("Hallo {i}\u{7}"), T);
    }
    assert_eq!(k.chat.len(), 100);
    assert_eq!(k.chat.back().unwrap().text, "Hallo 119");
    let id = k.chat.back().unwrap().id;
    assert!(k.chat_loeschen(id, "chef", T));
    assert!(k.chat_seit(0).iter().all(|z| z.id != id));
    k.aufraeumen(T + 8 * 86_400);
    assert!(k.chat.is_empty(), "nach 7 Tagen weg");
    assert!(k.ausgang().iter().any(|a| matches!(a, Aenderung::Aufraeumen { .. })));
}

#[test]
fn chat_frist_in_stunden_und_null() {
    let mut k = kern();
    k.einstellen(json!({"chat_stunden": 2}).as_object().unwrap(), "x", T).unwrap();
    k.chat_ablegen("konto_x", "Anna", "frisch", T);
    k.aufraeumen(T + 3600);
    assert_eq!(k.chat.len(), 1, "nach 1 Stunde noch da");
    k.aufraeumen(T + 3 * 3600);
    assert!(k.chat.is_empty(), "nach 3 Stunden weg");
    k.einstellen(json!({"chat_stunden": 0}).as_object().unwrap(), "x", T).unwrap();
    k.ausgang();
    let id = k.chat_ablegen("konto_x", "Anna", "fluechtig", T);
    assert!(id > 0 && k.chat.is_empty(), "0 = nicht speichern");
    assert!(!k.ausgang().iter().any(|a| matches!(a, Aenderung::Chat(_))));
}

#[test]
fn alte_chat_tage_werden_stunden() {
    let mut w = einstellungen::Werte::default();
    w.laden("chat_tage", json!(3));
    assert_eq!(w.zahl("chat_stunden"), 72);
    w.laden("chat_stunden", json!(5));
    assert_eq!(w.zahl("chat_stunden"), 5, "neuer Wert geht vor");
}
