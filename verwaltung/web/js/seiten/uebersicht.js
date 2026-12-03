// Übersicht: Spieler, Spitzen, Größe, Auslastung mit Verläufen der letzten Stunde.
import { holen, senden } from "../api.js";
import { datum, dauer, fragen, groesse, h, melden } from "../ui.js";
import { verlauf } from "../grafik.js";

const KURVEN = [
  ["online", "Spieler online", "--neon-pink", (w) => w],
  ["tick_ms", "Tick-Zeit (ms)", "--neon-cyan", (w) => w.toFixed(2)],
  ["cpu", "CPU (%)", "--neon-yellow", (w) => (w < 0 ? "—" : w.toFixed(1))],
  ["speicher", "Speicher", "--neon-violet", groesse],
  ["nachrichten_s", "Nachrichten/s", "--neon-green", (w) => w.toFixed(1)],
  ["bytes_s", "Bandbreite", "--neon-orange", (w) => `${groesse(w)}/s`],
];

export async function zeigen(ziel, ich) {
  ziel.append(h("h1", {}, "Übersicht"));
  const box = h("div");
  ziel.append(box, aktionen(ich));
  const neu = async () => box.replaceChildren(...inhalt(await holen("/uebersicht")));
  await neu();
  const takt = setInterval(() => neu().catch(() => {}), 5000);
  return () => clearInterval(takt);
}

function kachel(titel, wert, zusatz = "") {
  return h("div", { klasse: "karte" }, h("h3", {}, titel), h("div", { klasse: "zahl" }, wert), h("div", { klasse: "leise" }, zusatz));
}

function inhalt(u) {
  const m = u.messwerte;
  const letzter = m.verlauf[m.verlauf.length - 1] || {};
  const out = [];
  if (u.zweifaktor_fehlt) out.push(h("div", { klasse: "band" }, "Zwei-Faktor ist nicht eingerichtet. ", h("a", { href: "#konto" }, "Jetzt einrichten")));
  const status = m.verbunden ? h("span", { klasse: "gruen" }, "● verbunden") : h("span", { klasse: "rot blinken" }, "● getrennt");
  out.push(h("p", {}, h("b", {}, u.name), " · Spielserver ", status));
  out.push(h("div", { klasse: "raster" },
    kachel("Online", `${u.online.length}/${u.max_spieler}`, u.online.join(", ") || "niemand"),
    kachel("Höchststand", m.hoechst_heute, `heute · gesamt ${m.hoechst_gesamt}`),
    kachel("Konten", u.konten, "registriert"),
    kachel("Karte", m.karte || "—", "aktiv im Spiel"),
    kachel("Speicher", groesse(u.speicher), "Weltstände und Karten"),
    kachel("Laufzeit", m.verbunden ? dauer(m.laufzeit) : "—", "seit Start des Spielservers"),
  ));
  out.push(h("h2", {}, "Auslastung (letzte Stunde)"));
  out.push(h("div", { klasse: "raster" }, KURVEN.map(([k, titel, farbe, form]) => {
    const werte = m.verlauf.map((p) => Math.max(p[k] ?? 0, 0));
    return h("div", { klasse: "karte" }, h("h3", {}, titel), h("div", { klasse: "zahl" }, letzter[k] == null ? "—" : form(letzter[k])), verlauf(werte, farbe));
  })));
  out.push(h("h2", {}, "Letzte Fehler"));
  const f = u.letzte_fehler;
  out.push(f.length ? h("div", { klasse: "karte mono" }, f.map((e) => h("div", {}, h("span", { klasse: "leise" }, datum(e.zeit), " "), e.text))) : h("p", { klasse: "leise" }, "Keine."));
  return out;
}

function aktionen(ich) {
  const text = h("input", { placeholder: "Nachricht an alle Spieler", maxlength: 200 });
  const rundruf = h("button", { onclick: async () => {
    try {
      await senden("/rundruf", { text: text.value });
      text.value = "";
      melden("Gesendet.");
    } catch (e) { melden(e.message, true); }
  } }, "Senden");
  const neustart = h("button", { klasse: "gefahr", onclick: async () => {
    if (!fragen("Spielserver jetzt neu starten? Er speichert vorher.")) return;
    try { await senden("/neustart"); melden("Neustart ausgelöst."); } catch (e) { melden(e.message, true); }
  } }, "Spielserver neu starten");
  return h("div", { klasse: "karte" }, h("h2", {}, "Betrieb"),
    ich.rang >= 1 ? h("div", { klasse: "knopfreihe" }, text, rundruf) : null,
    ich.rang >= 2 ? h("div", { klasse: "knopfreihe" }, neustart) : null);
}
