use super::*;

fn json_von(v: &Value) -> Vec<u8> {
    v.to_string().into_bytes()
}

#[test]
fn nur_erlaubte_anfragen_gehen_zum_spiel_mit_eigenem_konto() {
    let m = json!({"typ": "schicht_starten", "anfrage_id": 1, "job": "pommesbude", "spieler_id": "k99"});
    let Weg::Spiel(n) = einordnen(&json_von(&m), "k1") else { panic!("nicht weitergeleitet") };
    assert_eq!(n["spieler_id"], "k1");
    for typ in [
        "laden_starten",
        "stadtplan_holen",
        "navi_ziel",
        "taxi_fahrt",
        "gegenstand_aktion",
        "wohnung_holen",
        "immobilien_holen",
        "auto_orten",
        "auto_holen",
        "musik_aendern",
        "musik_katalog_holen",
        "haustier_holen",
        "haustier_aendern",
        "laeden_holen",
        "moebel_katalog_holen",
        "wohnungen_holen",
        "wohnung_pruefen",
        "moebel_nutzen",
        "besuch",
    ] {
        let m = json!({"typ": typ, "anfrage_id": 4});
        assert!(matches!(einordnen(&json_von(&m), "k1"), Weg::Spiel(_)), "{typ} nicht weitergeleitet");
    }
    for typ in ["hallo", "bewegung", "testbuchung", "chat_senden", "laden_kaufen", "auto_einsteigen", "auto_abstellen"]
    {
        let m = json!({"typ": typ, "anfrage_id": 2});
        let Weg::Antwort(a) = einordnen(&json_von(&m), "k1") else { panic!("{typ} weitergeleitet") };
        assert_eq!((a["code"].as_str(), a["anfrage_id"].as_i64()), (Some("verboten"), Some(2)));
    }
    let Weg::Antwort(p) = einordnen(br#"{"typ":"ping","anfrage_id":3}"#, "k1") else { panic!() };
    assert_eq!(p["typ"], "pong");
}

#[test]
fn unbrauchbares_wird_abgewiesen() {
    let lang = format!(r#"{{"typ":"handy_aendern","anfrage_id":1,"x":"{}"}}"#, "a".repeat(MAX_ANFRAGE));
    for roh in [&b"kaputt"[..], b"[1]", br#"{"typ":"schicht_beenden"}"#, lang.as_bytes()] {
        assert!(matches!(einordnen(roh, "k1"), Weg::Antwort(a) if a["code"] == "ungueltig"));
    }
}

#[test]
fn bremse_je_verbindung() {
    let start = Instant::now();
    let mut b = Bremse::neu(start);
    assert!((0..STOSS as usize).all(|_| b.nehmen(start)));
    assert!(!b.nehmen(start));
    assert_eq!(b.verstoesse, 1);
    assert!(b.nehmen(start + Duration::from_secs(1)));
}

#[test]
fn verteilen_trifft_alle_geraete_eines_kontos() {
    let v = Verteiler::default();
    let (a, mut ra) = v.dazu("k1", "Anna").unwrap();
    let (_, mut rb) = v.dazu("k1", "Anna").unwrap();
    let (_, mut rc) = v.dazu("k2", "Ben").unwrap();
    v.verteilen("k1", 0, &json!(1));
    v.verteilen("k1", a, &json!(2));
    v.verteilen("k2", a, &json!(3));
    assert_eq!((ra.try_recv().unwrap(), ra.try_recv().unwrap()), (json!(1), json!(2)));
    assert_eq!(rb.try_recv().unwrap(), json!(1));
    assert!(rb.try_recv().is_err() && rc.try_recv().is_err());
    assert!(!v.weg(a), "ein Gerät bleibt");
    assert_eq!(v.anmeldungen().len(), 2);
}

#[test]
fn geraete_je_konto_begrenzt() {
    let v = Verteiler::default();
    let offen: Vec<_> = (0..MAX_JE_KONTO).map(|_| v.dazu("k1", "Anna").unwrap()).collect();
    assert!(v.dazu("k1", "Anna").is_none());
    assert!(v.dazu("k2", "Ben").is_some());
    drop(offen);
}
