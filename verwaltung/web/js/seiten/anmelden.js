// Anmeldung der Verwalter; ohne Verwalter die einmalige Einrichtung mit dem Code aus dem Log.
import { senden } from "../api.js";
import { feld, formular, h, melden } from "../ui.js";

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
  box.append(h("div", { klasse: "karte hell" }, h("h1", {}, "Verwaltung"), h("p", { klasse: "leise" }, "Server-Verwaltung von Neon Pixel City"), form));
  form.querySelector("input").focus();
  void weiter;
}

function einrichtung(box, weiter) {
  const form = formular(
    [
      feld("code", "Einrichtungscode (steht im Log des Dienstes)", { required: true, autocomplete: "off" }),
      feld("name", "Name des Betreibers", { required: true, autocomplete: "username" }),
      feld("passwort", "Passwort (mindestens 10 Zeichen)", { type: "password", required: true, autocomplete: "new-password" }),
    ],
    "Einrichten",
    async (d) => {
      await senden("/einrichten", d);
      melden("Eingerichtet. Bitte anmelden.");
      zeigen(box.parentElement, true, weiter);
    },
  );
  box.append(h("div", { klasse: "karte hell" }, h("h1", {}, "Einrichtung"), h("p", { klasse: "leise" }, "Noch gibt es keinen Verwalter. Lege den ersten Betreiber an."), form));
}
