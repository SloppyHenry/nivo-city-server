// Kleine Verlaufslinie als SVG (ohne Bibliothek). Farbe als CSS-Variable.
const NS = "http://www.w3.org/2000/svg";

export function verlauf(werte, farbe = "--neon-cyan", hoehe = 48) {
  const svg = document.createElementNS(NS, "svg");
  const breite = 240;
  svg.setAttribute("viewBox", `0 0 ${breite} ${hoehe}`);
  svg.setAttribute("preserveAspectRatio", "none");
  svg.setAttribute("class", "verlauf");
  svg.style.width = "100%";
  svg.style.height = `${hoehe}px`;
  if (werte.length < 2) return svg;
  const max = Math.max(...werte, 1e-9);
  const punkte = werte.map((w, i) => `${(i / (werte.length - 1)) * breite},${hoehe - 2 - (w / max) * (hoehe - 4)}`);
  const flaeche = document.createElementNS(NS, "polygon");
  flaeche.setAttribute("points", `0,${hoehe} ${punkte.join(" ")} ${breite},${hoehe}`);
  flaeche.style.fill = `color-mix(in srgb, var(${farbe}) 15%, transparent)`;
  const linie = document.createElementNS(NS, "polyline");
  linie.setAttribute("points", punkte.join(" "));
  linie.style.fill = "none";
  linie.style.stroke = `var(${farbe})`;
  linie.style.strokeWidth = "2";
  linie.setAttribute("vector-effect", "non-scaling-stroke");
  linie.style.filter = `drop-shadow(0 0 3px var(${farbe}))`;
  svg.append(flaeche, linie);
  return svg;
}
