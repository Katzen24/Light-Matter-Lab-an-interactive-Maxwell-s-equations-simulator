import { bench as size, chips, materials, measured, silicon } from "./boot.js";
import { pieceName } from "./bench.js";
import { amperes, chance, density, equivalentOf, insulatorOf } from "./chip.js";
import { element, facts, fixed, maths, percent, powerOfTen, rich } from "./format.js";
import { t } from "./i18n.js";
import { own, readPieces } from "./state.js";

function table(heads, rows) {
  const made = element("table", undefined, "results");
  const head = element("tr");
  head.append(...heads.map((text) => element("th", text)));
  made.append(head);
  for (const row of rows) {
    const line = element("tr");
    line.append(...row.map((text) => element("td", text)));
    made.append(line);
  }
  return made;
}

function sourceList(entries) {
  const list = element("ul", undefined, "sources");
  for (const [name, text, link] of entries) {
    const item = element("li");
    const origin = element(link ? "a" : "span", text);
    if (link) Object.assign(origin, { href: link, target: "_blank", rel: "noreferrer" });
    item.append(element("b", name), origin);
    list.append(item);
  }
  return list;
}

const micron = (value) => (value === null ? "–" : `${fixed(value, 2)} µm`);

export function benchText(state, rays) {
  const values = own(state);
  const pieces = readPieces(values.pieces);
  const words = [
    t("The lamp is on the left. Each ray goes straight until it meets a surface; there it bends by Snell's law and loses the part that Fresnel's equations send back."),
    t("Put a convex lens to gather the light, a concave one to spread it and a prism to separate the colours. The light crosses the pieces in the order you give them."),
  ];
  const sections = [];
  if (rays?.readings.length) {
    const many = rays.readings.length > 1;
    sections.push([
      many ? t("Each colour by its own path") : t("Rays and formula"),
      table([t("Colour"), t("Focus, rays"), t("Focus, formula"), t("Direction"), t("Leaves by the right")], rays.readings.map((entry) => [
        `${entry.wavelength} nm`,
        entry.focus && entry.focus > size.length ? `${micron(entry.focus)} ${t("(outside)")}` : micron(entry.focus),
        micron(entry.paraxial),
        entry.direction === null ? "–" : `${fixed(entry.direction, 2)}°`,
        percent(entry.through),
      ])),
      rich(t("Distances start at the lamp. The formula is the one for thick lenses in line and rays close to the axis; there is none when a piece is a prism, is turned or is off the axis. There is no focus when part of the light leaves by the top or the bottom, and that part does not count in the last column."), "p", "hint"),
    ]);
  }
  if (pieces.length) {
    sections.push([
      t("The pieces, in order"),
      table(["", t("Material"), t("Index"), t("Place")], pieces.map((piece, n) => [`${n + 1}. ${pieceName(piece.kind)}`, materials.get(piece.key).name, rays?.indices[n] ? fixed(rays.indices[n], 4) : "–", `${piece.x}, ${piece.y} µm`])),
      rich(t("Index at {nm} nm. Each colour uses its own.", { nm: values.wavelength }), "p", "hint"),
    ]);
  }
  sections.push(
    [
      t("The formula"),
      maths("n_1\\sin\\theta_1=n_2\\sin\\theta_2", true),
      maths("\\frac1f=(n-1)\\left[\\frac1{R_1}-\\frac1{R_2}+\\frac{(n-1)\\,t}{n\\,R_1R_2}\\right]", true),
      rich(t("Snell's law acts on each ray at each face. The lens maker's formula is what remains of it for rays close to the axis."), "p", "hint"),
    ],
    [
      t("Why the colours separate"),
      rich(t("The index $n$ of glass is higher for blue than for red, so blue bends more. A prism opens the colours like a fan and a lens focuses blue closer than red. The index of each colour comes from the published measurements, not from a chosen number.")),
    ],
    [
      t("Rays or waves"),
      rich(t("Rays are an approximation for pieces much larger than the wave. This bench is 36 µm long, so the waves view, which solves Maxwell's equations, also shows what rays cannot: a focus with a width, light that spreads by itself and echoes that add up or cancel.")),
      rich(t("The waves view uses the single wavelength you choose, also when the lamp is white. At this size a beam spreads by itself almost as much as a prism separates the colours."), "p", "hint"),
    ],
  );
  if (!pieces.length) return { words, sections };
  const used = [...new Set(pieces.map((piece) => piece.key))].map((key) => materials.get(key));
  sections.push([t("Where the material data come from"), sourceList(used.map(({ name, source, link }) => [name, t(source), link]))]);
  return { words, sections };
}

export function chipText(state, chip) {
  const { voltage, thickness, scene, gate, depth, energy } = own(state);
  const insulator = insulatorOf(state);
  const ready = chip?.data && chip.kind === scene ? chip.data : null;
  const words = [
    t("The gate of a transistor controls the channel without touching it: a layer of insulator lies between them. To make chips smaller, that layer was thinned to about five atoms."),
    t("An electron is also a wave. In the insulator it does not have enough energy to exist as a particle, but its wave does not stop at once: it fades. If the layer ends before the wave does, the electron appears on the other side. That is the tunnel effect, and it is a leak nobody can plug."),
  ];
  const sections = [];
  if (scene === "electron") {
    words.push(t("A single electron never splits. The faint light beyond the wall is the chance of finding the whole electron there."));
    if (ready) {
      const { crossed, expected, single, wkb, total, cells, cell_nm: cell, step_fs: step, steps } = ready.meta;
      sections.push([
        t("Theory and simulation"),
        table(["", t("Chance of crossing")], [
          [t("Simulation, the moving wave"), chance(crossed)],
          [t("Exact, for every energy in this wave"), chance(expected)],
          [t("Exact, for its middle energy"), chance(single)],
          [t("Quick formula (WKB)"), chance(wkb)],
        ]),
        rich(t("A short wave holds many energies, and the higher ones cross more easily. That is why the second line is the one to compare."), "p", "hint"),
      ]);
      sections.push([
        t("The calculation"),
        facts([
          [t("Grid"), cells.toLocaleString("en-US"), t("points {nm} nm apart", { nm: fixed(cell, 3) })],
          [t("Time step"), `${fixed(1000 * step, 1)} as`, t("{n} steps", { n: steps.toLocaleString("en-US") })],
          [t("Total chance at the end"), fixed(total, 9), t("it must stay at 1")],
        ]),
      ]);
    }
    sections.push([
      t("What the engine solves"),
      maths("i\\hbar\\,\\partial_t\\psi=-\\frac{\\hbar^2}{2}\\,\\partial_x\\!\\left(\\frac1{m(x)}\\,\\partial_x\\psi\\right)+U(x)\\,\\psi", true),
      rich(t("Schrödinger's equation across the layer, advanced step by step (Crank and Nicolson's method). Up and down in the picture the wave spreads as a free electron does, with its exact formula."), "p", "hint"),
    ]);
  } else {
    if (ready) {
      sections.push([
        t("In numbers"),
        facts([
          [t("Leakage"), `${density(ready.density)} A/cm²`, t("at {v} V", { v: voltage })],
          [t("This transistor"), amperes(ready.current), t("{l} × {w} nm of gate", { l: gate, w: depth })],
          [t("Electrons each second"), powerOfTen(ready.rate)],
          [t("Heat in 1 cm² of gates"), `${density(ready.power)} W`, t("from this leak alone")],
          [t("Electrons in the channel"), Math.round(ready.waiting).toLocaleString("en-US"), t("from the capacitance")],
          [t("Chance of crossing"), chance(ready.crossing), t("each time one hits the wall")],
        ]),
      ]);
      if (insulator.key !== "sio2") {
        sections.push([
          t("Why the insulator was changed"),
          rich(t("{name} controls the channel as well as {eq} nm of SiO₂ while being {nm} nm thick. That SiO₂ would leak {times} times more in this model.", { name: insulator.name, eq: fixed(equivalentOf(state), 2), nm: thickness, times: density(ready.silica / ready.density) })),
        ]);
      }
    }
    sections.push([
      t("Real chips"),
      table([t("Node"), t("Year"), t("Insulator"), t("Thickness"), t("Leakage, this model")], chips.map((entry) => [entry.node, `${entry.year}`, entry.insulator === "sio2" ? "SiO₂" : "HfO₂", `${entry.thickness} nm`, `${density(entry.current)} A/cm²`])),
      rich(t("The thickness and the voltage are published. The leakage is computed here, not measured. The 65 nm chip could not go thinner than the 90 nm one, and in 2007 the 45 nm chip changed the material. Its real layer also has some SiO₂ under the hafnium, which this model leaves out."), "p", "hint"),
    ]);
    sections.push([
      t("Against measurements"),
      table([t("Oxide"), t("Voltage"), t("Published"), t("This model")], measured.map((point) => [`${point.thickness} nm`, `${point.voltage} V`, `${density(point.measured)} A/cm²`, `${density(point.model)} A/cm²`])),
      rich(t("Nothing was adjusted to match. The published voltage is that of the gate and here it is the one across the oxide, so a factor of two or three is expected. Both agree on the main fact: the leakage grows ten times for every 0.2 nm less."), "p", "hint"),
    ]);
    sections.push([
      t("The formula"),
      maths("J=\\frac{4\\pi q\\,m_e k_BT}{h^3}\\int T(E)\\,\\ln\\frac{1+e^{(E_F-E)/k_BT}}{1+e^{(E_F-qV-E)/k_BT}}\\,dE", true),
      rich(t("Tsu and Esaki's formula: how many electrons arrive with each energy, times the chance $T(E)$ that they cross."), "p", "hint"),
    ]);
  }
  const kappa = Math.sqrt((insulator.mass * Math.max(0, insulator.barrier - voltage / 2 - (scene === "electron" ? energy : silicon.fermi))) / 0.0380998212);
  sections.push([
    t("Why thickness matters so much"),
    maths("T\\approx e^{-2\\kappa d},\\qquad \\kappa=\\frac{\\sqrt{2m(\\Phi-E)}}{\\hbar}", true),
    ...(kappa > 0 ? [maths(`\\kappa\\approx ${kappa.toFixed(1)}\\ \\text{nm}^{-1},\\quad 2\\kappa d\\approx ${(2 * kappa * thickness).toFixed(1)}`, true)] : []),
    rich(t("The thickness $d$ is in the exponent. Removing one atom does not add a little leakage, it multiplies it."), "p", "hint"),
  ]);
  sections.push([
    t("Where the numbers come from"),
    sourceList([
      [insulator.name, `${t("wall of {eV} eV, mass {m}, permittivity {k}", { eV: insulator.barrier, m: insulator.mass, k: insulator.permittivity })}. ${insulator.source}`, insulator.link],
      ...(scene === "leakage" ? [...new Map(chips.map((entry) => [entry.source, [t("Chip of {node}", { node: entry.node }), entry.source, entry.link]])).values()] : []),
      ...(scene === "leakage" ? measured.map((point) => [t("Measured at {nm} nm", { nm: point.thickness }), point.source, point.link]) : []),
      [t("Silicon"), t("mass {m} in motion and {d} to count states, 300 K. The highest filled level is {f} eV above the band edge: that value is my choice, typical of heavily doped silicon.", { m: silicon.mass, d: silicon.density, f: silicon.fermi }), ""],
    ]),
  ]);
  return { words, sections };
}
