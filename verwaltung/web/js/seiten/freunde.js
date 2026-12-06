// Invite friends (code, link, QR), access (server password), connections direct/relay.
// Background: nivo-city-server README, "Remote access".
import { holen, senden } from "../api.js";
import { datum, fragen, groesse, h, melden, feld, formular } from "../ui.js";

const RANG_BETREIBER = 3;

async function kopieren(text) {
  try {
    await navigator.clipboard.writeText(text);
    melden("Kopiert.");
  } catch {
    melden("Kopieren nicht möglich, bitte von Hand markieren.", true);
  }
}

export async function zeigen(ziel, ich) {
  ziel.append(h("h1", {}, "Freunde einladen"));
  const box = h("div");
  ziel.append(box);
  const neu = async () => box.replaceChildren(...inhalt(await holen("/fern"), ich, neu));
  await neu();
  const takt = setInterval(() => holen("/fern").then((f) => verbindungenZeigen(box, f)).catch(() => {}), 5000);
  return () => clearInterval(takt);
}

function inhalt(f, ich, neu) {
  if (!f.aktiv) {
    return [h("div", { klasse: "karte" }, h("p", { klasse: "leise" }, "Der Fernzugang ist aus (NPV_FERN=aus). Spieler erreichen den Server nur über Adresse und Port."))];
  }
  const betreiber = ich.rang >= RANG_BETREIBER;
  const code = f.code || "(noch keiner – Koordinator nicht erreicht)";
  const einladen = h("div", { klasse: "karte" },
    h("h3", {}, "Einladungscode"),
    h("div", { klasse: "geheimnis" }, code),
    h("p", { klasse: "leise" }, "Im Spiel unter „Mehrspieler → Direkt verbinden“ eingeben, oder den Link schicken."),
    h("p", {}, "Link: ", h("span", { klasse: "mono" }, f.link)),
    h("img", { src: `/api/admin/fern/qr.svg?c=${encodeURIComponent(f.code)}`, alt: "QR-Code des Einladungslinks", width: 200, height: 200 }),
    h("div", { klasse: "knopfreihe" },
      h("button", { onclick: () => kopieren(f.code) , disabled: !f.code }, "Code kopieren"),
      h("button", { onclick: () => kopieren(f.link) }, "Link kopieren"),
      betreiber ? h("button", { klasse: "gefahr", onclick: async () => {
        if (!fragen("Neuen Code würfeln? Der alte gilt dann nicht mehr (gespeicherte Server bei Freunden funktionieren weiter).")) return;
        try { await senden("/fern/code_neu"); melden("Neuer Code."); neu(); } catch (e) { melden(e.message, true); }
      } }, "Code neu würfeln") : null),
    h("p", { klasse: "leise" }, "Volle Server-ID: ", h("span", { klasse: "mono" }, f.id)),
    h("p", { klasse: "leise" }, `Koordinator: ${f.koordinator || "aus"} · ${f.status}`));
  return [einladen, zugang(f, betreiber, neu), h("div", { "data-verbindungen": "" }, verbindungen(f))];
}

function zugang(f, betreiber, neu) {
  const kopf = [h("h3", {}, "Zugang"), h("p", {}, f.passwort ? "Serverpasswort ist gesetzt: Nur wer es kennt, kommt hinein." : "Kein Serverpasswort: Jeder mit dem Code kommt hinein.")];
  if (!betreiber) return h("div", { klasse: "karte" }, kopf);
  const form = formular([feld("passwort", "Neues Serverpasswort (leer = aus)", { type: "password", autocomplete: "new-password", maxlength: 64 })],
    "Speichern", async (d, el) => {
      await senden("/fern/passwort", d);
      el.reset();
      melden(d.passwort ? "Passwort gesetzt, alle Gäste getrennt." : "Passwort entfernt.");
      neu();
    });
  const raus = h("button", { klasse: "gefahr", onclick: async () => {
    if (!fragen("Alle verbundenen Gäste trennen und gespeicherte Zugänge verwerfen?")) return;
    await senden("/fern/trennen");
    melden("Alle getrennt.");
    neu();
  } }, "Alle hinauswerfen");
  return h("div", { klasse: "karte" }, kopf, h("p", { klasse: "leise" }, "Beim Ändern verfallen alle gespeicherten Zugänge (30 Tage gültig)."), form, raus);
}

function verbindungen(f) {
  const v = f.verbindungen || [];
  return h("div", { klasse: "karte" },
    h("h3", {}, "Verbindungen"),
    h("p", {}, `${f.direkt} direkt · ${f.relay} über Relay · Relay-Daten seit Start: ${groesse(f.relay_bytes)}`),
    v.length ? h("div", { klasse: "tabelle" }, h("table", {},
      h("tr", {}, ["Knoten", "Seit", "Weg", "Ping"].map((t) => h("th", {}, t))),
      v.map((x) => h("tr", {}, h("td", { klasse: "mono" }, x.knoten), h("td", {}, datum(x.seit)),
        h("td", {}, h("span", { klasse: `abz ${x.direkt ? "gruen" : "gelb"}` }, x.direkt ? "direkt" : "Relay")),
        h("td", {}, `${x.rtt_ms} ms`)))))
      : h("p", { klasse: "leise" }, "Niemand über den Fernzugang verbunden."));
}

function verbindungenZeigen(box, f) {
  const alt = box.querySelector("[data-verbindungen]");
  if (alt && f.aktiv) alt.replaceChildren(verbindungen(f));
}
