//! E-mail against a fake SMTP server in the test (never real mails): test mail, confirmation,
//! "forgot password" with the code from the mail.
mod hilfe;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

/// Minimal SMTP receiver: every mail (DATA part) goes into the channel.
async fn fake_smtp() -> (u16, mpsc::UnboundedReceiver<String>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            tokio::spawn(sitzung(s, tx.clone()));
        }
    });
    (port, rx)
}

async fn sitzung(s: tokio::net::TcpStream, tx: mpsc::UnboundedSender<String>) {
    let (r, mut w) = s.into_split();
    let mut zeilen = BufReader::new(r).lines();
    w.write_all(b"220 fake\r\n").await.unwrap();
    let (mut daten, mut mail) = (false, String::new());
    while let Ok(Some(z)) = zeilen.next_line().await {
        if daten {
            if z == "." {
                daten = false;
                tx.send(std::mem::take(&mut mail)).ok();
                w.write_all(b"250 ok\r\n").await.ok();
            } else {
                mail.push_str(&z);
                mail.push('\n');
            }
            continue;
        }
        let befehl = z.to_ascii_uppercase();
        let antwort: &[u8] = match () {
            _ if befehl.starts_with("EHLO") => b"250-fake\r\n250 8BITMIME\r\n",
            _ if befehl.starts_with("DATA") => {
                daten = true;
                b"354 los\r\n"
            }
            _ if befehl.starts_with("QUIT") => b"221 tschuess\r\n",
            _ => b"250 ok\r\n",
        };
        w.write_all(antwort).await.ok();
    }
}

async fn naechste(rx: &mut mpsc::UnboundedReceiver<String>) -> String {
    tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv()).await.expect("Mail kommt").unwrap()
}

/// Six-digit code from the mail text.
fn code(mail: &str) -> String {
    mail.lines().map(str::trim).find(|z| z.len() == 6 && z.chars().all(|c| c.is_ascii_digit())).unwrap().into()
}

#[tokio::test]
async fn testmail_bestaetigung_und_vergessen() {
    let (port, mut rx) = fake_smtp().await;
    let mut d = hilfe::starten().await;
    d.als_betreiber().await;
    let smtp = json!({"smtp_host": "127.0.0.1", "smtp_port": port, "smtp_sicherheit": "keine",
        "smtp_absender": "server@example.org", "registrierung": "offen"});
    assert_eq!(d.post("/api/admin/einstellungen", smtp).await.0, 200);
    let (st, t) = d.post("/api/admin/mail/test", json!({"an": "ich@example.org"})).await;
    assert_eq!(st, 200, "{t}");
    assert!(naechste(&mut rx).await.contains("ich@example.org"));
    let reg = json!({"nick": "Berta", "email": "berta@example.org", "passwort": "geheim12345"});
    let (st, a): (u16, Value) = d.post("/api/spiel/registrieren", reg).await;
    assert_eq!(st, 200, "{a}");
    let c = code(&naechste(&mut rx).await);
    let (st, b) = d.post("/api/spiel/bestaetigen", json!({"sitzung": a["sitzung"], "code": c})).await;
    assert_eq!(st, 200, "{b}");
    assert_eq!(d.post("/api/spiel/vergessen", json!({"kennung": "berta@example.org"})).await.0, 200);
    let c = code(&naechste(&mut rx).await);
    let neu = json!({"kennung": "Berta", "code": c, "passwort": "neuesPasswort1"});
    assert_eq!(d.post("/api/spiel/passwort_neu", neu).await.0, 200);
    let (st, _) = d.post("/api/spiel/anmelden", json!({"kennung": "Berta", "passwort": "neuesPasswort1"})).await;
    assert_eq!(st, 200);
    assert_eq!(d.post("/api/spiel/vergessen", json!({"kennung": "gibtsnicht"})).await.0, 200, "verrät nichts");
}
