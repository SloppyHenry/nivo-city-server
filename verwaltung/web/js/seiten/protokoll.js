// Protokoll: filterbar nach Art, Text und Zeitraum.
import { holen } from "../api.js";
import { datum, h } from "../ui.js";

const ARTEN = ["fehler", "ausfall", "start", "beitritt", "verlassen", "anmeldung", "fehlversuch", "admin", "chat_mod"];
const FARBE = { fehler: "rot", ausfall: "rot", fehlversuch: "gelb", admin: "pink", chat_mod: "pink", start: "cyan", beitritt: "gruen", verlassen: "leise" };

export async function zeigen(ziel) {
  const art = h("select", {}, h("option", { value: "" }, "alle Arten"), ARTEN.map((a) => h("option", { value: a }, a)));
  const text = h("input", { type: "search", placeholder: "Text enthält …" });
  const von = h("input", { type: "date" });
  const liste = h("div", { klasse: "tabelle" });
  const laden = async () => {
    const p = new URLSearchParams({ art: art.value, text: text.value, anzahl: 500 });
    if (von.value) p.set("von", Math.floor(new Date(von.value).getTime() / 1000));
    const { eintraege } = await holen(`/protokoll?${p}`);
    liste.replaceChildren(eintraege.length ? h("table", {}, h("tr", {}, ["Zeit", "Art", "Eintrag"].map((t) => h("th", {}, t))),
      eintraege.map((e) => h("tr", {}, h("td", { klasse: "eng" }, datum(e.zeit)), h("td", {}, h("span", { klasse: `abz ${FARBE[e.art] || ""}` }, e.art)), h("td", { klasse: "mono" }, e.text))))
      : h("p", { klasse: "leise" }, "Keine Einträge."));
  };
  [art, text, von].forEach((el) => el.addEventListener("input", laden));
  ziel.append(h("h1", {}, "Protokoll"), h("div", { klasse: "karte zwei" }, art, text, von), h("p", { klasse: "leise" }, "Aufbewahrung: siehe Einstellungen → Protokoll."), liste);
  await laden();
}
