//! The requests a companion app may send to the game server.

/// What an app may ask the game server. Same list as `ALLOWED` in the game's
/// `companion_desk.gd`; the game checks again.
pub(super) const ERLAUBT: [&str; 38] = [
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
    // Furniture: shop catalog, own apartments, dry run of a furnishing step.
    "moebel_katalog_holen",
    "wohnungen_holen",
    "wohnung_pruefen",
    // Using furniture at home: from the phone the owner switches lamps, TV and radio.
    "moebel_nutzen",
    // Visits: ringing, door opener, invitations, visit right, ratings.
    "besuch",
];
