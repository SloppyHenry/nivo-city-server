// Einstieg: Status prüfen, anmelden oder einrichten, dann Seiten nach dem #-Teil der Adresse.
import { holen, senden, setzeCsrf } from "./api.js";
import { h } from "./ui.js";
import * as anmelden from "./seiten/anmelden.js";

const RANG = { beobachter: 0, moderator: 1, administrator: 2, betreiber: 3 };
const SEITEN = [
  ["uebersicht", "Übersicht", 0],
  ["freunde", "Freunde einladen", 0],
  ["einstellungen", "Einstellungen", 0],
  ["benutzer", "Benutzer", 0],
  ["einladungen", "Einladungen", 2],
  ["karten", "Karten", 0],
  ["chat", "Chat", 0],
  ["protokoll", "Protokoll", 0],
  ["email", "E-Mail", 3],
  ["verwalter", "Verwalter", 3],
  ["konto", "Mein Konto", 0],
];

let ich = null;
let aufraeumen = null;
const inhalt = () => document.getElementById("inhalt");

async function start() {
  const status = await holen("/status");
  if (!status.angemeldet) {
    anmelden.zeigen(inhalt(), status.eingerichtet, start);
    return;
  }
  ich = await holen("/ich");
  setzeCsrf(ich.csrf);
  ich.rang = RANG[ich.rolle] ?? 0;
  kopfZeigen();
  window.addEventListener("hashchange", seiteZeigen);
  seiteZeigen();
}

function kopfZeigen() {
  const nav = document.getElementById("nav");
  nav.replaceChildren(...SEITEN.filter((s) => ich.rang >= s[2]).map(([id, titel]) => h("a", { href: `#${id}`, "data-seite": id }, titel)));
  nav.classList.remove("versteckt");
  document.getElementById("wer").textContent = `${ich.name} · ${ich.rolle}`;
  const ab = document.getElementById("abmelden");
  ab.classList.remove("versteckt");
  ab.onclick = async () => {
    await senden("/abmelden");
    location.hash = "";
    location.reload();
  };
  document.getElementById("menue").onclick = () => nav.classList.toggle("offen");
}

async function seiteZeigen() {
  let id = location.hash.slice(1) || "uebersicht";
  if (ich.wechsel) id = "konto";
  if (!SEITEN.some((s) => s[0] === id && ich.rang >= s[2])) id = "uebersicht";
  document.querySelectorAll("nav a").forEach((a) => a.classList.toggle("aktiv", a.dataset.seite === id));
  document.getElementById("nav").classList.remove("offen");
  if (aufraeumen) aufraeumen();
  aufraeumen = null;
  const modul = await import(`./seiten/${id}.js`);
  const ziel = inhalt();
  ziel.replaceChildren();
  aufraeumen = (await modul.zeigen(ziel, ich)) || null;
}

start().catch((e) => {
  inhalt().replaceChildren(h("p", { klasse: "rot" }, `Der Dienst antwortet nicht: ${e.message}`));
});
