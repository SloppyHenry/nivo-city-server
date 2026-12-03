// Verwalter und Rollen (nur Betreiber).
import { holen, senden } from "../api.js";
import { datum, feld, formular, fragen, h, melden } from "../ui.js";

const ROLLEN = ["betreiber", "administrator", "moderator", "beobachter"];

export async function zeigen(ziel) {
  const liste = h("div", { klasse: "tabelle" });
  const neu = h("div");
  const laden = async () => {
    const { verwalter } = await holen("/verwalter");
    liste.replaceChildren(h("table", {}, h("tr", {}, ["Name", "Rolle", "Zwei-Faktor", "Zuletzt", ""].map((t) => h("th", {}, t))),
      verwalter.map((v) => zeile(v, laden))));
  };
  const rolle = h("label", {}, "Rolle", h("select", { name: "rolle" }, ROLLEN.map((r) => h("option", { value: r, selected: r === "moderator" }, r))));
  const form = formular([feld("name", "Name", { required: true }), rolle], "Anlegen", async (d) => {
    const { einmalpasswort } = await senden("/verwalter", d);
    neu.replaceChildren(h("p", {}, `Einmal-Passwort für ${d.name} (muss beim ersten Anmelden geändert werden):`), h("div", { klasse: "geheimnis" }, einmalpasswort));
    laden();
  });
  ziel.append(h("h1", {}, "Verwalter"), liste, h("div", { klasse: "karte" }, h("h2", {}, "Neuer Verwalter"), form, neu));
  await laden();
}

function zeile(v, laden) {
  const wahl = h("select", {}, ROLLEN.map((r) => h("option", { value: r, selected: r === v.rolle }, r)));
  const tun = async (pfad, daten, text) => {
    try { await senden(pfad, daten); melden(text); laden(); } catch (e) { melden(e.message, true); }
  };
  const basis = `/verwalter/${encodeURIComponent(v.name)}`;
  return h("tr", {}, h("td", { klasse: "pink" }, v.name, v.gesperrt ? h("span", { klasse: "abz rot" }, "gesperrt") : null),
    h("td", {}, wahl), h("td", {}, v.zweifaktor ? h("span", { klasse: "abz gruen" }, "an") : h("span", { klasse: "abz gelb" }, "fehlt")),
    h("td", {}, datum(v.zuletzt)),
    h("td", {}, h("div", { klasse: "knopfreihe" },
      h("button", { klasse: "klein", onclick: () => tun(`${basis}/aendern`, { rolle: wahl.value, gesperrt: v.gesperrt }, "Rolle geändert.") }, "Rolle speichern"),
      h("button", { klasse: "klein gefahr", onclick: () => tun(`${basis}/aendern`, { rolle: v.rolle, gesperrt: !v.gesperrt }, v.gesperrt ? "Entsperrt." : "Gesperrt.") }, v.gesperrt ? "Entsperren" : "Sperren"),
      v.zweifaktor ? h("button", { klasse: "klein", onclick: () => fragen("Zwei-Faktor zurücksetzen?") && tun(`${basis}/zweifaktor_aus`, {}, "Zurückgesetzt.") }, "2FA zurücksetzen") : null,
      h("button", { klasse: "klein gefahr", onclick: () => fragen(`${v.name} löschen?`) && tun(`${basis}/loeschen`, {}, "Gelöscht.") }, "Löschen"))));
}
