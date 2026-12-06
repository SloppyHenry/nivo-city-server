//! Validation rules for nick, e-mail and password, the same as in the game (`AccountRules`,
//! `PlayerName`). Every check returns `None` or `(feld, text)`.

pub const MIN_PASSWORT: usize = 10;
pub const MAX_PASSWORT: usize = 128;
const MAX_EMAIL: usize = 254;
const ERLAUBT: &str = "abcdefghijklmnopqrstuvwxyzäöüß0123456789 -_";

pub type Fehler = Option<(&'static str, String)>;

/// Comparison form (case-insensitive).
pub fn schluessel(text: &str) -> String {
    text.trim().to_lowercase()
}

pub fn nick(n: &str) -> Fehler {
    let t = n.trim();
    let len = t.chars().count();
    if !(3..=16).contains(&len) {
        return Some(("nick", "Der Name braucht 3 bis 16 Zeichen.".into()));
    }
    if let Some(c) = t.chars().find(|c| !ERLAUBT.contains(c.to_lowercase().next().unwrap_or(*c)) && *c != 'ẞ') {
        return Some(("nick", format!("Im Namen ist „{c}“ nicht erlaubt.")));
    }
    if schluessel(t) == "lokal" {
        return Some(("nick", format!("Der Name „{t}“ ist reserviert.")));
    }
    None
}

pub fn email(e: &str) -> Fehler {
    let t = e.trim();
    if t.is_empty() {
        return Some(("email", "Bitte eine E-Mail-Adresse angeben.".into()));
    }
    if t.len() > MAX_EMAIL || !email_form(t) {
        return Some(("email", "Diese E-Mail-Adresse sieht nicht richtig aus.".into()));
    }
    None
}

fn email_form(t: &str) -> bool {
    let Some((lokal, domain)) = t.split_once('@') else { return false };
    let teile: Vec<&str> = domain.split('.').collect();
    !lokal.is_empty()
        && !t.chars().any(char::is_whitespace)
        && !domain.contains('@')
        && teile.len() >= 2
        && teile.iter().all(|p| !p.is_empty())
        && teile.last().is_some_and(|p| p.chars().count() >= 2)
}

pub fn passwort(p: &str) -> Fehler {
    let n = p.chars().count();
    if n < MIN_PASSWORT {
        return Some(("passwort", format!("Das Passwort braucht mindestens {MIN_PASSWORT} Zeichen.")));
    }
    if n > MAX_PASSWORT {
        return Some(("passwort", format!("Das Passwort ist zu lang (höchstens {MAX_PASSWORT} Zeichen).")));
    }
    None
}

/// Text for display and chat: control characters removed, length limited.
pub fn reiner_text(t: &str, max: usize) -> String {
    t.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regeln_wie_im_spiel() {
        assert!(nick("Anna").is_none());
        assert!(nick("Jürgen_2").is_none());
        assert!(nick("ab").is_some());
        assert!(nick("a<b>c").is_some());
        assert!(nick("Lokal").is_some());
        assert!(email("anna@example.org").is_none());
        assert!(email("anna@example").is_some());
        assert!(email("an na@example.org").is_some());
        assert!(passwort("123456789").is_some());
        assert!(passwort("1234567890").is_none());
        assert_eq!(reiner_text("a\u{7}b\n c", 10), "ab c");
    }
}
