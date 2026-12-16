// Settings as a form built from the service's description; restart values are marked.
import { holen, senden } from "../api.js";
import { h, melden } from "../ui.js";

const GRUPPEN = { server: "Server", welt: "Welt", wetter: "Wetter", liste: "Serverliste", zugang: "Zugang", chat: "Chat", protokoll: "Protokoll" };

export async function zeigen(ziel, ich, nurGruppe = null) {
  const { beschreibung, werte } = await holen("/einstellungen");
  const darf = ich.rang >= (nurGruppe === "email" ? 3 : 2);
  const form = h("form");
  const gruppen = nurGruppe ? { [nurGruppe]: "" } : GRUPPEN;
  for (const [g, titel] of Object.entries(gruppen)) {
    const felder = beschreibung.filter((b) => b.gruppe === g).map((b) => eingabe(b, werte[b.schluessel], darf));
    form.append(h("div", { klasse: "karte" }, titel ? h("h2", {}, titel) : null, felder));
  }
  if (darf) form.append(h("button", { klasse: "haupt", type: "submit" }, "Speichern"));
  form.addEventListener("submit", (ev) => speichern(ev, form, beschreibung, werte));
  if (!nurGruppe) ziel.append(h("h1", {}, "Einstellungen"));
  ziel.append(form);
}

function eingabe(b, wert, darf) {
  const f = b.form;
  const attr = { name: b.schluessel, disabled: !darf };
  let el;
  if (f.art === "schalter") el = h("input", { ...attr, type: "checkbox", checked: !!wert });
  else if (f.art === "wahl") el = h("select", attr, f.werte.map((w) => h("option", { value: w, selected: w === wert }, w)));
  else if (f.art === "zahl") el = h("input", { ...attr, type: "number", min: f.min, max: f.max, value: wert });
  else if (f.art === "geheim") el = h("input", { ...attr, type: "password", autocomplete: "new-password", placeholder: wert ? "gespeichert (leer lassen = behalten)" : "" });
  else el = h("input", { ...attr, maxlength: f.max, value: wert ?? "" });
  const marke = b.neustart ? h("span", { klasse: "abz gelb", title: "Wirkt nach Neustart des Spielservers" }, "Neustart") : null;
  if (f.art === "schalter") return h("label", {}, el, b.titel, " ", marke, h("div", { klasse: "feldfehler", "data-fehler": b.schluessel }));
  return h("label", {}, b.titel, " ", marke, el, h("div", { klasse: "feldfehler", "data-fehler": b.schluessel }));
}

async function speichern(ev, form, beschreibung, alt) {
  ev.preventDefault();
  form.querySelectorAll(".feldfehler").forEach((f) => (f.textContent = ""));
  const neu = {};
  for (const b of beschreibung) {
    const el = form.elements[b.schluessel];
    if (!el) continue;
    const v = b.form.art === "schalter" ? el.checked : b.form.art === "zahl" ? Number(el.value) : el.value;
    if (b.form.art === "geheim" ? v !== "" : v !== alt[b.schluessel]) neu[b.schluessel] = v;
  }
  try {
    const r = await senden("/einstellungen", neu);
    melden(r.neustart.length ? `Gespeichert. Neustart nötig für: ${r.neustart.join(", ")}` : "Gespeichert.");
    Object.assign(alt, neu);
  } catch (e) {
    const ziel = form.querySelector(`[data-fehler="${e.feld}"]`);
    if (ziel) ziel.textContent = e.message;
    else melden(e.message, true);
  }
}
