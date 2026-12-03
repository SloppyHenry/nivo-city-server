// Aufrufe der Verwaltungs-API: Cookie geht automatisch mit, ändernde Aufrufe tragen X-CSRF.
let csrf = "";

export function setzeCsrf(wert) {
  csrf = wert || "";
}

export class ApiFehler extends Error {
  constructor(status, daten) {
    super(daten.text || `Fehler ${status}`);
    this.status = status;
    this.feld = daten.feld || "";
  }
}

async function rufen(methode, pfad, daten) {
  const opt = { method: methode, headers: {}, credentials: "same-origin" };
  if (methode !== "GET") {
    opt.headers["x-csrf"] = csrf;
    opt.headers["content-type"] = "application/json";
    opt.body = JSON.stringify(daten ?? {});
  }
  const r = await fetch(`/api/admin${pfad}`, opt);
  const json = await r.json().catch(() => ({}));
  if (!r.ok) {
    throw new ApiFehler(r.status, json);
  }
  return json;
}

export const holen = (pfad) => rufen("GET", pfad);
export const senden = (pfad, daten) => rufen("POST", pfad, daten);
