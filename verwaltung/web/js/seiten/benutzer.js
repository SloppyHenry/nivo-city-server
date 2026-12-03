// Benutzer: Liste mit Suche; Aktionen je Konto (sperren, bannen, stumm, Whitelist, …).
import { holen, senden } from "../api.js";
import { datum, fragen, h, melden } from "../ui.js";

const DAUER = [["60", "1 Stunde"], ["1440", "1 Tag"], ["10080", "7 Tage"], ["43200", "30 Tage"], ["0", "dauerhaft"]];

export async function zeigen(ziel, ich) {
  const suche = h("input", { placeholder: "Suchen (Name oder E-Mail)", type: "search" });
  const tabelle = h("div", { klasse: "tabelle" });
  const detail = h("div");
  ziel.append(h("h1", {}, "Benutzer"), h("div", { klasse: "karte" }, suche), tabelle, detail);
  const neu = async () => {
    const { konten } = await holen("/konten");
    const s = suche.value.toLowerCase();
    const liste = konten.filter((k) => !s || k.nick.toLowerCase().includes(s) || k.email.includes(s));
    tabelle.replaceChildren(tafel(liste, (k) => detail.replaceChildren(aktionen(k, ich, neu))));
  };
  suche.addEventListener("input", neu);
  await neu();
}

function zustand(k) {
  const z = [k.online ? h("span", { klasse: "abz gruen" }, "online") : h("span", { klasse: "abz leise" }, "offline")];
  if (k.sperre) z.push(h("span", { klasse: "abz rot" }, k.sperre.art === "bann" ? "gebannt" : "gesperrt"));
  if (k.stumm_bis * 1000 > Date.now()) z.push(h("span", { klasse: "abz gelb" }, "stumm"));
  if (k.whitelist) z.push(h("span", { klasse: "abz cyan" }, "whitelist"));
  if (!k.bestaetigt) z.push(h("span", { klasse: "abz leise" }, "unbestätigt"));
  return z;
}

function tafel(liste, waehlen) {
  if (!liste.length) return h("p", { klasse: "leise" }, "Keine Konten.");
  return h("table", {},
    h("tr", {}, ["Name", "Zustand", "E-Mail", "Registriert", "Zuletzt gesehen", ""].map((t) => h("th", {}, t))),
    liste.map((k) => h("tr", {},
      h("td", { klasse: "pink" }, k.nick), h("td", {}, zustand(k)), h("td", { klasse: "mono" }, k.email),
      h("td", {}, datum(k.angelegt)), h("td", {}, datum(k.zuletzt)),
      h("td", {}, h("button", { klasse: "klein", onclick: () => waehlen(k) }, "Verwalten")))));
}

function auswahl(name, optionen) {
  return h("select", { name }, optionen.map(([w, t]) => h("option", { value: w }, t)));
}

async function tun(pfad, daten, text, neu) {
  try {
    const r = await senden(pfad, daten);
    melden(text);
    await neu();
    return r;
  } catch (e) {
    melden(e.message, true);
    return null;
  }
}

function aktionen(k, ich, neu) {
  const basis = `/konten/${k.id}`;
  const dauer = auswahl("dauer", DAUER);
  const grund = h("input", { placeholder: "Grund (für den Spieler sichtbar)", maxlength: 200 });
  const stummDauer = auswahl("stumm", DAUER.slice(0, 4));
  const code = h("div");
  const knopf = (titel, f, klasse = "") => h("button", { klasse, onclick: f }, titel);
  const mod = ich.rang >= 1, admin = ich.rang >= 2;
  return h("div", { klasse: "karte hell" },
    h("h2", {}, k.nick), h("p", { klasse: "leise mono" }, k.id),
    k.sperre ? h("p", { klasse: "rot" }, `${k.sperre.art === "bann" ? "Gebannt" : "Gesperrt"} ${k.sperre.bis ? `bis ${datum(k.sperre.bis)}` : "dauerhaft"} ${k.sperre.grund ? `– ${k.sperre.grund}` : ""}`) : null,
    mod ? h("div", {}, h("h3", {}, "Sperren"), h("div", { klasse: "zwei" }, dauer, grund), h("div", { klasse: "knopfreihe" },
      knopf("Sperren", () => tun(`${basis}/sperren`, { minuten: Number(dauer.value), grund: grund.value, art: "sperre" }, "Gesperrt.", neu), "gefahr"),
      knopf("Bannen", () => fragen(`${k.nick} dauerhaft bannen?`) && tun(`${basis}/sperren`, { grund: grund.value, art: "bann" }, "Gebannt.", neu), "gefahr"),
      k.sperre ? knopf("Entsperren", () => tun(`${basis}/entsperren`, {}, "Entsperrt.", neu)) : null)) : null,
    mod ? h("div", {}, h("h3", {}, "Chat und Spiel"), h("div", { klasse: "knopfreihe" }, stummDauer,
      knopf("Stummschalten", () => tun(`${basis}/stumm`, { minuten: Number(stummDauer.value) }, "Stumm geschaltet.", neu)),
      knopf("Stumm aufheben", () => tun(`${basis}/stumm`, { minuten: 0 }, "Wieder frei.", neu)),
      knopf("Rauswerfen", () => tun(`${basis}/rauswerfen`, {}, "Getrennt.", neu), "gefahr"))) : null,
    admin ? h("div", {}, h("h3", {}, "Konto"), h("div", { klasse: "knopfreihe" },
      knopf(k.whitelist ? "Von Whitelist nehmen" : "Auf Whitelist", () => tun(`${basis}/whitelist`, { an: !k.whitelist }, "Whitelist geändert.", neu)),
      knopf("Passwort-Code erzeugen", async () => {
        const r = await tun(`${basis}/passwortcode`, {}, "Code erzeugt.", neu);
        if (r) code.replaceChildren(h("p", {}, "Einmal-Code für „Passwort vergessen“ im Spiel (30 min gültig):"), h("div", { klasse: "geheimnis" }, r.code));
      }),
      knopf("Konto löschen", () => fragen(`Konto ${k.nick} endgültig löschen?`) && tun(`${basis}/loeschen`, {}, "Gelöscht.", neu), "gefahr")), code) : null);
}
