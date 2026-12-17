// Admin login; without admins the setup: name and password, then optionally two-factor.
import { senden, setzeCsrf } from "../api.js";
import { feld, formular, h } from "../ui.js";
import { zweifaktor } from "./konto.js";

export function zeigen(ziel, eingerichtet, weiter) {
  document.getElementById("nav").classList.add("versteckt");
  const box = h("div", { klasse: "allein" });
  ziel.replaceChildren(box);
  if (eingerichtet) anmeldung(box, weiter);
  else einrichtung(box, weiter);
}

function anmeldung(box, weiter) {
  let mitCode = false;
  const code = feld("code", "Code aus der Authenticator-App", { autocomplete: "one-time-code", inputmode: "numeric" });
  code.classList.add("versteckt");
  const form = formular(
    [feld("name", "Name", { autocomplete: "username", required: true }), feld("passwort", "Passwort", { type: "password", autocomplete: "current-password", required: true }), code],
    "Anmelden",
    async (d) => {
      try {
        await senden("/anmelden", d);
        location.reload();
      } catch (e) {
        if (e.feld === "code" && !mitCode) {
          mitCode = true;
          code.classList.remove("versteckt");
          code.querySelector("input").focus();
        }
        throw e;
      }
    },
  );
  box.append(h("div", { klasse: "karte hell" }, h("h1", {}, "Verwaltung"), h("p", { klasse: "leise" }, "Server-Verwaltung von Nivo City"), form));
  form.querySelector("input").focus();
  void weiter;
}

function einrichtung(box, weiter) {
  const form = formular(
    [
      feld("name", "Name des Betreibers", { required: true, autocomplete: "username" }),
      feld("passwort", "Passwort (mindestens 10 Zeichen)", { type: "password", required: true, autocomplete: "new-password" }),
      feld("wiederholen", "Passwort wiederholen", { type: "password", required: true, autocomplete: "new-password" }),
    ],
    "Einrichten",
    async (d) => {
      if (d.passwort !== d.wiederholen) throw new Error("Die Passwörter stimmen nicht überein.");
      const { csrf } = await senden("/einrichten", { name: d.name, passwort: d.passwort });
      setzeCsrf(csrf);
      box.replaceChildren(h("div", { klasse: "karte hell" }, h("h1", {}, "Eingerichtet"),
        h("p", { klasse: "leise" }, "Optional: Zwei-Faktor mit einer Authenticator-App einrichten."),
        zweifaktor({ zweifaktor: false }),
        h("button", { onclick: () => location.reload() }, "Weiter zur Verwaltung")));
    },
  );
  box.append(h("div", { klasse: "karte hell" }, h("h1", {}, "Einrichtung"), h("p", { klasse: "leise" }, "Noch gibt es keinen Verwalter. Lege Name und Passwort des Betreibers fest."), form));
  form.querySelector("input").focus();
  void weiter;
}
