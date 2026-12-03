// Chat mitlesen (laufend), Nachrichten löschen, Absender stummschalten.
import { holen, senden } from "../api.js";
import { h, melden } from "../ui.js";

export async function zeigen(ziel, ich) {
  const liste = h("div", { klasse: "karte mono rollen" });
  let zuletzt = 0;
  const zeilen = new Map();
  const neu = async () => {
    const { zeilen: neue } = await holen(`/chat?nach=${zuletzt}`);
    for (const { zeile, stumm } of neue) {
      zuletzt = Math.max(zuletzt, zeile.id);
      const el = zeileBauen(zeile, stumm, ich);
      zeilen.set(zeile.id, el);
      liste.append(el);
    }
    if (neue.length) liste.scrollTop = liste.scrollHeight;
    if (!liste.children.length) liste.append(h("p", { klasse: "leise", id: "leer" }, "Noch keine Nachrichten."));
    else liste.querySelector("#leer")?.remove();
  };
  ziel.append(h("h1", {}, "Chat"), h("p", { klasse: "leise" }, "Aktualisiert alle 3 Sekunden."), liste);
  await neu();
  const takt = setInterval(() => neu().catch(() => {}), 3000);
  return () => clearInterval(takt);
}

function zeileBauen(z, stumm, ich) {
  const zeit = new Date(z.zeit * 1000).toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" });
  const el = h("div", { klasse: "chatzeile" },
    h("span", { klasse: "leise" }, zeit), h("span", { klasse: stumm ? "gelb" : "pink" }, `${z.name}:`), h("span", { klasse: "breit" }, z.text));
  if (ich.rang >= 1) {
    el.append(h("button", { klasse: "klein gefahr", title: "Nachricht löschen", onclick: async () => {
      try { await senden(`/chat/${z.id}/loeschen`); el.remove(); } catch (e) { melden(e.message, true); }
    } }, "✕"), h("button", { klasse: "klein", title: "10 Minuten stumm", onclick: async () => {
      try { await senden(`/konten/${z.konto}/stumm`, { minuten: 10 }); melden(`${z.name} 10 min stumm.`); } catch (e) { melden(e.message, true); }
    } }, "Stumm"));
  }
  return el;
}
