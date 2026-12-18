//! The requests a companion app may send to the game server.

/// What an app may ask the game server. Same list as `ALLOWED` in the game's
/// `companion_desk.gd`; the game checks again.
pub(super) const ERLAUBT: [&str; 33] = [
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
    // Own car: locate it, have it towed home.
    "auto_orten",
    "auto_holen",
    // Inventory, apartment and property market.
    "gegenstand_aktion",
    "wohnung_holen",
    "wohnung_aendern",
    "wohnung_handeln",
    "immobilien_holen",
    // Music player, pets and shops.
    "musik_aendern",
    "musik_katalog_holen",
    "haustier_holen",
    "haustier_aendern",
    "laeden_holen",
];
