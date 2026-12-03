//! E-Mail über SMTP (lettre, TLS über rustls). Zugangsdaten nie protokollieren.
use crate::app::App;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

#[derive(Clone)]
pub struct Zugang {
    pub host: String,
    pub port: u16,
    /// `tls`, `starttls` oder `keine`.
    pub sicherheit: String,
    pub benutzer: String,
    pub passwort: String,
    pub absender: String,
}

/// Zugang aus den Einstellungen; `None` ohne Host oder Absender.
pub fn zugang(app: &App) -> Option<Zugang> {
    let schluessel = app.konfig.schluessel.clone();
    app.mit(|k| {
        let e = &k.einstellungen;
        k.mail_moeglich().then(|| Zugang {
            host: e.text("smtp_host"),
            port: e.zahl("smtp_port") as u16,
            sicherheit: e.text("smtp_sicherheit"),
            benutzer: e.text("smtp_benutzer"),
            passwort: crate::geheim::entschluesseln(&schluessel, &e.text("smtp_passwort")).unwrap_or_default(),
            absender: e.text("smtp_absender"),
        })
    })
}

fn transport(z: &Zugang) -> Result<AsyncSmtpTransport<Tokio1Executor>, String> {
    let b = match z.sicherheit.as_str() {
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&z.host).map_err(|e| e.to_string())?,
        "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&z.host).map_err(|e| e.to_string())?,
        _ => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&z.host),
    };
    let b = b.port(z.port).timeout(Some(Duration::from_secs(15)));
    let b =
        if z.benutzer.is_empty() { b } else { b.credentials(Credentials::new(z.benutzer.clone(), z.passwort.clone())) };
    Ok(b.build())
}

/// Eine Textmail senden; der Fehlertext enthält nie Zugangsdaten.
pub async fn senden(z: &Zugang, an: &str, betreff: &str, text: &str) -> Result<(), String> {
    let von = z.absender.parse().map_err(|_| "Absender ist keine gültige Adresse".to_string())?;
    let an = an.parse().map_err(|_| "Empfänger ist keine gültige Adresse".to_string())?;
    let m = Message::builder()
        .from(von)
        .to(an)
        .subject(betreff)
        .header(ContentType::TEXT_PLAIN)
        .body(text.to_string())
        .map_err(|e| e.to_string())?;
    transport(z)?.send(m).await.map(|_| ()).map_err(|e| format!("SMTP: {e}"))
}

/// Code-Mail im Hintergrund; Fehler landen im Protokoll.
pub fn code_senden(app: std::sync::Arc<App>, an: String, nick: String, code: String, zweck: &'static str) {
    let Some(z) = zugang(&app) else { return };
    tokio::spawn(async move {
        let (betreff, satz) = match zweck {
            "bestaetigung" => ("E-Mail bestätigen", "bestätige deine E-Mail-Adresse mit diesem Code"),
            _ => ("Neues Passwort", "setze dein neues Passwort mit diesem Code"),
        };
        let name = app.mit(|k| k.einstellungen.text("name"));
        let text = format!("Hallo {nick},\n\n{satz}:\n\n    {code}\n\nDer Code gilt 30 Minuten.\n\n{name}\n");
        if let Err(e) = senden(&z, &an, &format!("{name}: {betreff}"), &text).await {
            app.mit(|k| {
                k.protokollieren("fehler", &format!("E-Mail an {an} fehlgeschlagen: {e}"), "", crate::zeit::jetzt())
            });
        }
    });
}
