// My account: change password (required after a one-time password) and set up two-factor.
import { senden } from "../api.js";
import { feld, formular, h, melden } from "../ui.js";

export async function zeigen(ziel, ich) {
  ziel.append(h("h1", {}, "Mein Konto"));
  if (ich.wechsel) ziel.append(h("div", { klasse: "band" }, "Bitte setze zuerst ein eigenes Passwort."));
  const pw = formular([
    feld("alt", "Bisheriges Passwort", { type: "password", required: true, autocomplete: "current-password" }),
    feld("neu", "Neues Passwort (mindestens 10 Zeichen)", { type: "password", required: true, autocomplete: "new-password" }),
  ], "Passwort ändern", async (d) => {
    await senden("/passwort", d);
    melden("Passwort geändert.");
    if (ich.wechsel) location.reload();
  });
  ziel.append(h("div", { klasse: "zwei" }, h("div", { klasse: "karte" }, h("h2", {}, "Passwort"), pw), zweifaktor(ich)));
}

export function zweifaktor(ich) {
  const box = h("div", { klasse: "karte" }, h("h2", {}, "Zwei-Faktor"));
  if (ich.zweifaktor) {
    box.append(h("p", { klasse: "gruen" }, "Eingerichtet. Bei jeder Anmeldung wird ein Code verlangt."));
    return box;
  }
  const schritt = h("div");
  box.append(h("p", { klasse: "gelb" }, "Nicht eingerichtet. Empfohlen für jedes Verwalter-Konto."), h("button", { klasse: "haupt", onclick: async () => {
    const { geheimnis, url } = await senden("/zweifaktor/beginnen");
    const form = formular([feld("code", "Code aus der App", { inputmode: "numeric", required: true, autocomplete: "one-time-code" })], "Bestätigen", async (d) => {
      const { wiederherstellung } = await senden("/zweifaktor/bestaetigen", d);
      schritt.replaceChildren(h("p", { klasse: "gruen" }, "Eingerichtet. Wiederherstellungs-Codes (je einmal gültig, jetzt notieren):"), h("div", { klasse: "geheimnis" }, wiederherstellung.join("  ")));
    });
    schritt.replaceChildren(h("p", {}, "In der Authenticator-App einen Eintrag mit diesem Schlüssel anlegen:"), h("div", { klasse: "geheimnis" }, geheimnis),
      h("p", { klasse: "leise mono" }, url), form);
  } }, "Einrichten"), schritt);
  return box;
}
