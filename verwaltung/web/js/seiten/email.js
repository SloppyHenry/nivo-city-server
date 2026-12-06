// E-mail: SMTP access (the password is never displayed) and test mail.
import { senden } from "../api.js";
import { h, melden } from "../ui.js";
import * as einstellungen from "./einstellungen.js";

export async function zeigen(ziel, ich) {
  ziel.append(h("h1", {}, "E-Mail"), h("p", { klasse: "leise" }, "Für die Bestätigung neuer Konten und „Passwort vergessen“. Ohne Zugang sind beide Wege im Spiel ausgeblendet."));
  await einstellungen.zeigen(ziel, ich, "email");
  const an = h("input", { type: "email", placeholder: "Empfänger der Testmail" });
  const knopf = h("button", { onclick: async () => {
    knopf.disabled = true;
    try { await senden("/mail/test", { an: an.value }); melden("Testmail gesendet."); } catch (e) { melden(e.message, true); }
    knopf.disabled = false;
  } }, "Testmail senden");
  ziel.append(h("div", { klasse: "karte" }, h("h2", {}, "Test"), an, h("div", { klasse: "knopfreihe" }, knopf)));
}
