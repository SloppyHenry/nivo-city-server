// Maps: upload (.npkarte from build mode), list, choose the active one, delete.
import { holen, senden } from "../api.js";
import { datum, fragen, groesse, h, melden } from "../ui.js";

export async function zeigen(ziel, ich) {
  const liste = h("div", { klasse: "tabelle" });
  const laden = async () => {
    const { karten, aktiv, laufend, kann } = await holen("/karten");
    liste.replaceChildren(h("table", {},
      h("tr", {}, ["Vorschau", "Karte", "Ordner", "Größe", "Hochgeladen", "Inhalt", "Zustand", ""].map((t) => h("th", {}, t))),
      karten.map((k) => h("tr", {},
        h("td", {}, k.eingebaut ? h("span", { klasse: "leise" }, "—") : h("img", {
          src: `/api/karten/${encodeURIComponent(k.id)}/vorschau`,
          alt: k.name,
          style: "width:96px;height:60px;object-fit:contain;background:#07040f;border:1px solid #a05cff;border-radius:3px;display:block",
          onerror: (e) => { e.target.style.display = "none"; },
        })),
        h("td", { klasse: "pink" }, k.name), h("td", { klasse: "mono" }, k.id),
        h("td", {}, k.eingebaut ? "eingebaut" : groesse(k.groesse)), h("td", {}, datum(k.geaendert)),
        h("td", {}, inhalt(k.inhalt, kann)),
        h("td", {}, k.id === aktiv ? h("span", { klasse: "abz gruen" }, "gewählt") : null,
          k.id === laufend ? h("span", { klasse: "abz cyan" }, "läuft") : null,
          k.id === aktiv && k.id !== laufend ? h("span", { klasse: "abz gelb" }, "Neustart nötig") : null),
        h("td", {}, ich.rang >= 2 ? knoepfe(k, aktiv, laufend, laden) : null)))));
  };
  ziel.append(h("h1", {}, "Karten"));
  if (ich.rang >= 2) ziel.append(hochladen(laden));
  ziel.append(liste);
  await laden();
}

// Content overview: format, terrain, water, built bridges/tunnels (not the automatic ones), street length; warns if the game server can't load it.
function inhalt(i, kann) {
  if (!i) return h("span", { klasse: "leise" }, "—");
  const zeilen = [
    `Format ${i.version}${i.braucht.length ? ` (${i.braucht.join(", ")})` : ""}`,
    `Gelände ${i.gelaende ? "ja" : "nein"} · Flüsse ${i.fluesse} · Seen ${i.seen}`,
    `gebaut: ${i.bruecken} ${i.bruecken === 1 ? "Brücke" : "Brücken"}, ${i.tunnel} Tunnel · Straßen ${(i.strassen_m / 1000).toLocaleString("de-DE", { maximumFractionDigits: 1 })} km`,
  ];
  const fehlt = kann && (i.version > kann.version || i.braucht.some((m) => !kann.merkmale.includes(m)));
  return h("div", { klasse: "leise" }, zeilen.map((z) => h("div", {}, z)),
    fehlt ? h("span", { klasse: "abz gelb" }, "Spielserver zu alt") : null);
}

function knoepfe(k, aktiv, laufend, laden) {
  const out = [];
  if (k.id !== aktiv) out.push(h("button", { klasse: "klein", onclick: async () => {
    try {
      await senden(`/karten/${k.id}/aktiv`);
      melden("Gewählt. Sie gilt nach dem Neustart des Spielservers.");
      laden();
    } catch (e) { melden(e.message, true); }
  } }, "Wählen"));
  if (!k.eingebaut && k.id !== aktiv && k.id !== laufend) out.push(h("button", { klasse: "klein gefahr", onclick: async () => {
    if (!fragen(`Karte ${k.name} löschen?`)) return;
    try { await senden(`/karten/${k.id}/loeschen`); melden("Gelöscht."); laden(); } catch (e) { melden(e.message, true); }
  } }, "Löschen"));
  return h("div", { klasse: "knopfreihe" }, out);
}

function hochladen(laden) {
  const datei = h("input", { type: "file", accept: ".npkarte,application/json" });
  const knopf = h("button", { klasse: "haupt", onclick: async () => {
    const f = datei.files[0];
    if (!f) return melden("Bitte eine .npkarte-Datei wählen.", true);
    try {
      const buendel = JSON.parse(await f.text());
      const r = await senden("/karten", buendel);
      melden(`Karte ${r.id} hochgeladen.`);
      datei.value = "";
      laden();
    } catch (e) { melden(e.message, true); }
  } }, "Hochladen");
  return h("div", { klasse: "karte" }, h("h2", {}, "Karte hochladen"),
    h("p", { klasse: "leise" }, "Im Spiel: Bau-Modus → „Karte exportieren“ erzeugt eine .npkarte-Datei. Gäste laden die aktive Karte beim Beitritt automatisch."),
    datei, h("div", { klasse: "knopfreihe" }, knopf));
}
