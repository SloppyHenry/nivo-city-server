// Einladungscodes erzeugen, ansehen, widerrufen.
import { holen, senden } from "../api.js";
import { datum, h, melden } from "../ui.js";

export async function zeigen(ziel) {
  const neu = h("div");
  const liste = h("div", { klasse: "tabelle" });
  const laden = async () => {
    const { einladungen } = await holen("/einladungen");
    liste.replaceChildren(einladungen.length ? h("table", {},
      h("tr", {}, ["Kennung", "Erzeugt", "Gültig bis", "Von", "Zustand", ""].map((t) => h("th", {}, t))),
      einladungen.map((e) => h("tr", {}, h("td", { klasse: "mono" }, e.kennung), h("td", {}, datum(e.angelegt)), h("td", {}, datum(e.ablauf)),
        h("td", {}, e.von), h("td", {}, zustand(e)),
        h("td", {}, offen(e) ? h("button", { klasse: "klein gefahr", onclick: async () => {
          await senden(`/einladungen/${e.kennung}/widerrufen`);
          melden("Widerrufen.");
          laden();
        } }, "Widerrufen") : null)))) : h("p", { klasse: "leise" }, "Noch keine Einladungen."));
  };
  const knopf = h("button", { klasse: "haupt", onclick: async () => {
    try {
      const { code } = await senden("/einladungen");
      neu.replaceChildren(h("p", {}, "Neuer Code (nur jetzt sichtbar, einmal gültig, 7 Tage):"), h("div", { klasse: "geheimnis" }, code));
      laden();
    } catch (e) { melden(e.message, true); }
  } }, "Einladung erzeugen");
  ziel.append(h("h1", {}, "Einladungen"), h("div", { klasse: "karte" }, h("p", { klasse: "leise" }, "Bei „Registrierung: einladung“ braucht jedes neue Konto einen Code."), knopf, neu), liste);
  await laden();
}

const offen = (e) => !e.widerrufen && !e.verbraucht_von && e.ablauf * 1000 > Date.now();

function zustand(e) {
  if (e.widerrufen) return h("span", { klasse: "abz rot" }, "widerrufen");
  if (e.verbraucht_von) return h("span", { klasse: "abz leise" }, `benutzt: ${e.verbraucht_von}`);
  if (e.ablauf * 1000 < Date.now()) return h("span", { klasse: "abz leise" }, "abgelaufen");
  return h("span", { klasse: "abz gruen" }, "offen");
}
