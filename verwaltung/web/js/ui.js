// Kleine DOM-Hilfen: Elemente bauen, Meldungen, Formulare mit Fehlern am Feld.
export function h(tag, attr = {}, ...kinder) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attr)) {
    if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k === "klasse") el.className = v;
    else if (v === true) el.setAttribute(k, "");
    else if (v !== false && v != null) el.setAttribute(k, v);
  }
  for (const k of kinder.flat()) {
    if (k != null && k !== false) el.append(k instanceof Node ? k : String(k));
  }
  return el;
}

export function melden(text, fehler = false) {
  const box = document.getElementById("meldung");
  const m = h("div", { klasse: fehler ? "fehler" : "" }, text);
  box.append(m);
  setTimeout(() => m.remove(), fehler ? 7000 : 3500);
}

// Fehler eines Aufrufs anzeigen: am Feld, wenn es eins gibt, sonst als Meldung.
export function fehlerZeigen(form, e) {
  const ziel = form && e.feld ? form.querySelector(`[data-fehler="${e.feld}"]`) : null;
  if (ziel) ziel.textContent = e.message;
  else melden(e.message, true);
}

// Feld mit Beschriftung und Fehlerzeile.
export function feld(name, titel, attr = {}) {
  return h("label", {}, titel, h("input", { name, ...attr }), h("div", { klasse: "feldfehler", "data-fehler": name }));
}

export function formular(felder, knopf, absenden) {
  const form = h("form", {}, felder, h("button", { klasse: "haupt", type: "submit" }, knopf));
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    form.querySelectorAll(".feldfehler").forEach((f) => (f.textContent = ""));
    const daten = Object.fromEntries(new FormData(form));
    try {
      await absenden(daten, form);
    } catch (e) {
      fehlerZeigen(form, e);
    }
  });
  return form;
}

export function datum(sek) {
  if (!sek) return "—";
  return new Date(sek * 1000).toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" });
}

export function groesse(bytes) {
  const e = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (bytes >= 1024 && i < e.length - 1) {
    bytes /= 1024;
    i++;
  }
  return `${bytes.toFixed(i ? 1 : 0)} ${e[i]}`;
}

export function dauer(sek) {
  const t = Math.floor(sek / 86400), s = Math.floor((sek % 86400) / 3600), m = Math.floor((sek % 3600) / 60);
  return t ? `${t} T ${s} h` : s ? `${s} h ${m} min` : `${m} min`;
}

export function fragen(text) {
  return window.confirm(text);
}
