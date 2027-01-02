import { materials } from "./boot.js";
import { describeRow, inText, isPulse, nameOf, viewTitle } from "./data.js";
import { button, element, facts, fixed, maths, percent, rich, scientific } from "./format.js";
import { t } from "./i18n.js";
import { benchText, chipText } from "./physics.js";
import { own, readFilms, sceneOf } from "./state.js";

const byKey = (field, key) => field?.meta.rows.find((row) => row.key === key);
const indexOf = (field, key) => field?.meta.materials.find(([name]) => name === key)?.[1] ?? null;
const angleTex = (value) => `${Number(value.toFixed(1))}^\\circ`;

function maxwell(state, dispersive) {
  const flat = own(state).polarisation === "s";
  const tex = flat
    ? "\\begin{aligned}\\varepsilon\\,\\partial_t E_z &= \\partial_x H_y - \\partial_y H_x\\\\ \\mu_0\\,\\partial_t H_x &= -\\partial_y E_z\\\\ \\mu_0\\,\\partial_t H_y &= \\partial_x E_z\\end{aligned}"
    : "\\begin{aligned}\\mu_0\\,\\partial_t H_z &= \\partial_y E_x - \\partial_x E_y\\\\ \\varepsilon\\,\\partial_t E_x &= \\partial_y H_z\\\\ \\varepsilon\\,\\partial_t E_y &= -\\partial_x H_z\\end{aligned}";
  const parts = [maths(tex, true), rich(t("These are Maxwell's equations when nothing changes out of the picture. The engine solves them step by step on a grid (Yee's method). Nothing else moves the wave."), "p", "hint")];
  if (dispersive) {
    parts.push(maths("\\ddot{P}+\\Gamma\\dot{P}+\\omega_0^2P=\\varepsilon_0\\,\\Delta\\varepsilon\\,\\omega_0^2E", true));
    parts.push(rich(t("The charges in the material answer the field with this equation. That gives metals and pulses their behaviour."), "p", "hint"));
  }
  return [t("What the engine solves"), ...parts];
}

const TEXTS = {
  slits(state) {
    const { count, spacing, wavelength, width } = own(state);
    const words =
      count === 1
        ? [
            t("Light passes through one opening and spreads out. The narrower the opening, the wider it spreads."),
            t("The dark directions are those where the two halves of the opening cancel each other."),
          ]
        : [
            t("Each opening sends out its own round wave. Where crests meet crests the light grows; where crests meet troughs it vanishes."),
            t("More distance between the slits brings the bright directions closer together. A longer wave moves them apart."),
          ];
    words.push(t("The wall is an ideal metal that lets nothing through."));
    const sine = count === 1 ? wavelength / width : wavelength / spacing;
    const tex = count === 1 ? "\\sin\\theta_1=\\frac{\\lambda}{a}" : "\\sin\\theta_m=\\frac{m\\,\\lambda}{d}";
    const result = sine < 1 ? `=${sine.toFixed(3)}\\;\\Rightarrow\\;\\theta_1=${angleTex((Math.asin(sine) * 180) / Math.PI)}` : `=${sine.toFixed(2)}>1`;
    const numbers = `\\sin\\theta_1=\\frac{${wavelength}}{${count === 1 ? width : spacing}}${result}`;
    const note = t("This textbook formula is for a screen far away and treats light as a simple scalar wave. With slits about one wave wide, the full equations give slightly different directions, and they depend on the polarisation.");
    return { words, sections: [[t("The formula"), maths(tex, true), maths(numbers, true), rich(note, "p", "hint")]] };
  },
  grating(state, field) {
    const { period, wavelength, ridges, depth } = own(state);
    const n = indexOf(field, ridges);
    const sections = [[t("The formula"), maths("\\sin\\theta_m=\\frac{m\\,\\lambda}{\\Lambda}", true), maths(`\\sin\\theta_1=\\frac{${wavelength}}{${period}}=${(wavelength / period).toFixed(3)}`, true)]];
    if (n) {
      const phase = (2 * Math.PI * (n - 1) * depth) / wavelength;
      sections.push([
        t("How much light goes to each direction"),
        maths(`\\varphi=\\frac{2\\pi(n-1)h}{\\lambda}=${phase.toFixed(2)}\\ \\text{rad}`, true),
        maths("\\eta_0=\\cos^2\\tfrac{\\varphi}{2},\\qquad \\eta_{m\\,\\text{odd}}=\\left(\\frac{2\\sin(\\varphi/2)}{\\pi m}\\right)^2", true),
        rich(t("This estimate assumes very shallow grooves. The simulation does not, so the two differ when the grooves are as deep as they are wide."), "p", "hint"),
      ]);
    }
    return {
      words: [
        t("A row of grooves delays the light in stripes. Beyond them the stripes add up only in a few directions, so one beam becomes several."),
        t("Each colour leaves at its own angle. That is how a CD shows a rainbow and how a spectrometer separates colours."),
      ],
      sections,
    };
  },
  lens(state, field) {
    const { curvature, glass } = own(state);
    const n = indexOf(field, glass);
    const sections = [
      [
        t("The formula"),
        maths("\\frac1f=(n-1)\\left[\\frac2R-\\frac{(n-1)\\,t}{n\\,R^2}\\right]", true),
        ...(n ? [maths(`n=${n.toFixed(4)},\\quad R=${curvature}\\ \\mathrm{\\mu m}`, true)] : []),
        rich(t("The lens maker's formula is only for rays close to the axis. Rays near the edge cross earlier, and a lens this small also bends the wave around itself, so the real focus is closer."), "p", "hint"),
      ],
      [t("The smallest spot"), maths("w\\approx\\frac{0.443\\,\\lambda}{\\text{NA}}", true), rich(t("No lens can make a spot of zero size, because light is a wave. This is the width at half brightness for a perfect flat lens."), "p", "hint")],
    ];
    return {
      words: [
        t("Light is slower inside glass. The thick middle of the lens delays the wave more than the edges, so the wave front curves and closes on one point."),
        t("This lens is only a few waves wide. A camera lens does the same with thousands of waves."),
      ],
      sections,
    };
  },
  guide(state, field) {
    const { core, cladding, order } = own(state);
    const low = indexOf(field, cladding);
    const high = indexOf(field, core);
    const tex = "\\kappa w=m\\pi+2\\arctan\\frac{\\rho\\,\\gamma}{\\kappa}";
    const numbers = "\\kappa=k_0\\sqrt{n_1^2-n_{\\text{eff}}^2},\\quad\\gamma=k_0\\sqrt{n_{\\text{eff}}^2-n_2^2}";
    const media = low && high ? [maths(`n_1=${high.toFixed(4)},\\quad n_2=${low.toFixed(4)},\\quad m=${order}`, true)] : [];
    return {
      words: [
        t("The strip in the middle has a higher index than what surrounds it, so the light reflects totally on both faces and cannot leave. Optical fibres work like this."),
        t("Only certain shapes of the wave fit in the strip. They are called modes, and the number is how many times the wave changes sign across it."),
        t("A small tail travels outside the strip. It is what lets light jump to a second guide."),
      ],
      sections: [[t("The formula"), maths(tex, true), maths(numbers, true), ...media, rich(t("$\\rho$ is 1 when the electric field points out of the picture and $(n_1/n_2)^2$ when the magnetic field does."), "p", "hint")]],
    };
  },
  cylinder(state) {
    const metal = materials.get(own(state).rod).metal;
    const words = metal
      ? [
          t("The light makes the free electrons of the metal swing. They send out their own wave and turn part of the light into heat."),
          t("When the electric field lies in the picture the electrons pile up at the surface, and the light next to a small rod can grow well above the incoming beam."),
        ]
      : [
          t("A round rod bends the light like a lens and focuses it just behind. The ripples around it are the incoming wave crossing the one the rod sends back."),
          t("If the rod is several waves wide, light can also run around inside its surface."),
        ];
    words.push(t("This case has an exact solution, so the whole picture can be checked, point by point."));
    return {
      words,
      sections: [
        [
          t("The exact solution"),
          maths("\\psi=\\sum_n c_n\\left[J_n(kr)-a_nH_n^{(1)}(kr)\\right]e^{in\\varphi}", true),
          maths("a_n=\\frac{q_nJ_n(ka)-J_n'(ka)}{q_nH_n^{(1)}(ka)-H_n^{(1)\\prime}(ka)}", true),
          rich(t("$J_n$ and $H_n^{(1)}$ are Bessel and Hankel functions, and $q_n$ holds the material. The efficiencies compare the light removed with the light that hits the rod."), "p", "hint"),
        ],
      ],
    };
  },
  pulse(state, field) {
    const { length, block } = own(state);
    const row = byKey(field, "group_index");
    const ideal = row?.ideal;
    const sections = [
      [
        t("The formula"),
        maths("n_g=n-\\lambda\\frac{dn}{d\\lambda},\\qquad \\Delta t=\\frac{L\\,(n_g-1)}{c}", true),
        ...(ideal ? [maths(`\\Delta t=\\frac{${length}\\ \\mathrm{\\mu m}\\times ${(ideal - 1).toFixed(4)}}{0.2998\\ \\mathrm{\\mu m/fs}}=${((length * (ideal - 1)) / 0.299792458).toFixed(2)}\\ \\text{fs}`, true)] : []),
        rich(t("The exact column includes every colour of the flash and its echoes inside the block. The delay is measured with a wide, flat flash on the same grid."), "p", "hint"),
      ],
    ];
    return {
      words: [
        t("A flash of a few femtoseconds enters. The upper half travels in air and the lower half through {name}, where it falls behind.", { name: inText(block) }),
        t("Such a short flash contains many colours, and glass slows each one differently. The flash as a whole moves at the group speed, which is lower than the speed of its crests."),
      ],
      sections,
    };
  },
  prisms(state, field, stack) {
    const { gap, angle, wavelength, polarisation, prism } = own(state);
    const known = stack?.facts;
    const beyond = known && known.decay_nm !== null;
    const words = beyond
      ? [
          t("Beyond {angle}° light cannot leave this glass: it all reflects. Yet the wave does not stop at the surface. It reaches a little into the air and fades quickly.", { angle: fixed(known.gap_critical, 1) }),
          t("If a second piece of glass is close enough to touch that fading wave, light appears on the other side. It crossed a gap where no ray can travel."),
          t("Electrons do the same with energy barriers. The mathematics is almost identical, and it is called tunnelling."),
        ]
      : [t("At this angle the light can leave the glass, so it crosses the gap as an ordinary wave and part of it bounces. Go beyond {angle}° to see it tunnel.", { angle: known ? fixed(known.gap_critical, 1) : "" })];
    const sections = [];
    if (beyond) {
      const n = known.incident_index;
      const eta = polarisation === "s" ? "\\frac{k_x^2+\\kappa^2}{2k_x\\kappa}" : "\\frac{k_x^2/n^4+\\kappa^2}{2k_x\\kappa/n^2}";
      sections.push([
        t("The formula"),
        maths(`T=\\left[1+\\left(${eta}\\right)^{2}\\sinh^2(\\kappa g)\\right]^{-1}`, true),
        maths(`\\kappa=\\frac{2\\pi}{\\lambda}\\sqrt{n^2\\sin^2\\theta-1}=\\frac{1}{${known.decay_nm.toFixed(0)}\\ \\text{nm}}`, true),
        maths(`n=${n.toFixed(4)},\\quad\\theta=${angle}^\\circ,\\quad g=${gap}\\ \\text{nm},\\quad\\lambda=${wavelength}\\ \\text{nm}`, true),
        rich(t("For a wide gap the light that crosses falls as $e^{-2\\kappa g}$: a straight line in the plot below."), "p", "hint"),
      ]);
    }
    const numbers = known && [
      [t("Limit angle"), `${fixed(known.gap_critical, 2)}°`, t("{name} to air", { name: inText(prism) })],
      ...(beyond ? [[t("Fades in"), `${fixed(known.decay_nm, 0)} nm`, t("to 37 % of the field")]] : []),
    ];
    return { words, sections, numbers };
  },
  guides(state, field) {
    const even = byKey(field, "even")?.ideal;
    const odd = byKey(field, "odd")?.ideal;
    const { wavelength } = own(state);
    const sections = [[t("The formula"), maths("L=\\frac{\\lambda}{2\\,(n_{\\text{even}}-n_{\\text{odd}})}", true)]];
    if (even && odd) sections[0].push(maths(`L=\\frac{${wavelength}\\ \\text{nm}}{2\\times ${(even - odd).toFixed(4)}}=${(wavelength / 2000 / (even - odd)).toFixed(2)}\\ \\mathrm{\\mu m}`, true));
    sections[0].push(rich(t("Two equal guides share two waves, one even and one odd, that travel at slightly different speeds. When they fall half a turn out of step, the light is in the other guide."), "p", "hint"));
    return {
      words: [
        t("All the light starts in the lower guide. Its tail reaches the upper one, and little by little everything crosses. Then it comes back."),
        t("The guides never touch. A wider gap makes the trip much longer, because the tail fades exponentially."),
        t("Fibre networks use this to split and mix signals."),
      ],
      sections,
    };
  },
  layers(state, field, stack) {
    const { angle, wavelength, incident, exit, films: text, polarisation } = own(state);
    const films = readFilms(text);
    const known = stack?.facts;
    const names = { from: inText(incident), to: inText(exit) };
    const words = [];
    const sections = [];
    const metal = films.some(({ key }) => materials.get(key).metal);
    if (!known) return { words, sections };
    const total = known.critical !== null && angle > known.critical;
    if (!films.length) {
      if (total) words.push(t("The light tries to leave the {from} at too flat an angle. Beyond {angle}° all of it returns: total reflection.", { ...names, angle: fixed(known.critical, 1) }));
      else if (materials.get(exit).metal) words.push(t("A metal lets the wave in only a few tens of nanometres. Most of it returns and the rest becomes heat."));
      else words.push(t("At the surface the wave splits in two. One part bounces at the same angle. The other goes on, at another speed, so it changes direction."));
      words.push(t("How much returns depends on the angle, on both materials and on how the field points."));
      if (known.refracted !== null) {
        const [n2] = known.exit_index;
        sections.push([
          t("Snell's law"),
          maths("n_1\\sin\\theta_1=n_2\\sin\\theta_2", true),
          maths(`${known.incident_index.toFixed(4)}\\,\\sin ${angleTex(angle)}=${n2.toFixed(4)}\\,\\sin ${angleTex(known.refracted)}`, true),
        ]);
      }
      const way = polarisation === "s" ? "r_s=\\frac{n_1\\cos\\theta_1-n_2\\cos\\theta_2}{n_1\\cos\\theta_1+n_2\\cos\\theta_2}" : "r_p=\\frac{n_2\\cos\\theta_1-n_1\\cos\\theta_2}{n_2\\cos\\theta_1+n_1\\cos\\theta_2}";
      sections.push([t("Fresnel's equation"), maths(way, true), maths(`R=|r_${polarisation}|^2=${percent(known[polarisation][0]).replace(" %", "\\,\\%").replace("−", "-")}`, true)]);
    } else {
      if (metal) words.push(t("The film is thinner than the distance light needs to die out in the metal, so part of the wave reaches the far side."));
      else words.push(t("Every surface returns a small wave. The thickness of the films decides if those small waves add up or cancel."));
      if (metal && total && polarisation === "p") words.push(t("Near one angle the light drives a wave of electrons along the outer face of the metal, a surface plasmon, and the reflection collapses. Sensors use that angle to detect molecules."));
      else if (metal) words.push(t("What does not return or cross heats the metal."));
      else words.push(films.length < 3 ? t("With a film a quarter of a wave thick, the wave from the back returns half a turn late and cancels the one from the front. Glasses and camera lenses use this.") : t("Many films, each a quarter of a wave thick, make every small wave return in step. Laser mirrors are made this way and absorb almost nothing."));
      sections.push([
        t("The formula"),
        maths("\\Gamma_j=\\frac{r_j+\\Gamma_{j+1}e^{2i\\delta_{j+1}}}{1+r_j\\Gamma_{j+1}e^{2i\\delta_{j+1}}},\\qquad \\delta_j=\\frac{2\\pi}{\\lambda}n_jd_j\\cos\\theta_j", true),
        rich(t("$r_j$ is Fresnel's equation at each surface and $\\Gamma_j$ is what returns from everything behind it. The calculation starts at the last surface."), "p", "hint"),
        ...(films.length === 1 && known.film_indices[0][1] < 0.01 ? [maths(`\\frac{\\lambda}{4n}=\\frac{${wavelength}}{4\\times ${known.film_indices[0][0].toFixed(4)}}=${(wavelength / 4 / known.film_indices[0][0]).toFixed(1)}\\ \\text{nm}`, true)] : []),
      ]);
    }
    const numbers = [];
    if (known.refracted !== null) numbers.push([t("Angle beyond"), `${fixed(known.refracted, 2)}°`, nameOf(exit)]);
    if (known.critical !== null) numbers.push([t("Limit angle"), `${fixed(known.critical, 2)}°`, t("total reflection beyond it")]);
    if (!films.length && known.brewster !== null) numbers.push([t("Brewster angle"), `${fixed(known.brewster, 2)}°`, t("no reflection with field p")]);
    return { words, sections, numbers };
  },
};

export function resultsTable(state, rows) {
  const lines = rows.map((row) => describeRow(state, row));
  const columns = [["ideal", t("Formula")], ["exact", state.mode === "bench" ? t("Rays") : rows.some((row) => row.key === "transmitted") ? t("Exact, this beam") : t("Exact")], ["simulated", t("Simulation")]].filter(([key]) => lines.some((row) => row[key]));
  const table = element("table", undefined, "results");
  const head = element("tr");
  head.append(element("th", ""), ...columns.map(([, name]) => element("th", name)));
  table.append(head);
  for (const row of lines) {
    const line = element("tr");
    line.append(element("td", row.label), ...columns.map(([key]) => element("td", row[key] || "–")));
    table.append(line);
  }
  return table;
}

function gridSection(report, pulse) {
  const list = [
    [t("Grid"), `${report.cells_x} × ${report.cells_y}`, t("cells of {nm} nm", { nm: fixed(report.cell_nm, 1) })],
    [t("Time step"), `${fixed(report.step_as, 1)} as`, t("{n} steps", { n: report.steps.toLocaleString("en-US") })],
    [t("Cells per wave"), fixed(report.points, 1), t("in the densest material")],
    [t("Speed error"), percent(report.phase_error), t("of the wave on this grid")],
  ];
  if (!pulse) list.push([t("Last change"), scientific(report.change), t("per oscillation, after {n}", { n: report.periods })]);
  list.push([t("Computed in"), `${fixed(report.seconds, 1)} s`, t("Courant number {value}", { value: fixed(report.courant, 3) })]);
  const parts = [t("The calculation"), facts(list)];
  if (!report.converged) parts.push(rich(t("The light had not settled completely when the time limit was reached. Take these numbers as approximate."), "p", "notice"));
  return parts;
}

function sources(state, field) {
  const list = element("ul", undefined, "sources");
  for (const [key, n, k] of field.meta.materials) {
    const { name, source, link } = materials.get(key);
    const item = element("li");
    item.append(element("b", name), ` n = ${fixed(n, 4)}${k > 1e-6 ? ` + ${k < 1e-3 ? scientific(k) : fixed(k, 4)}i` : ""}`);
    const origin = element(link ? "a" : "span", t(source));
    if (link) Object.assign(origin, { href: link, target: "_blank", rel: "noreferrer" });
    item.append(origin);
    list.append(item);
  }
  return [t("Where the material data come from"), list];
}

export function explain(host, { state, field, stack, rays, chip }, openLimits) {
  const page = element("div");
  const optics = state.mode !== "chip";
  const known = { bench: () => benchText(state, rays), chip: () => chipText(state, chip) }[state.mode];
  const { words, sections, numbers } = known ? known() : TEXTS[sceneOf(state)](state, field, stack);
  page.append(element("h2", viewTitle(state)), ...words.map((text) => rich(text)));
  const add = ([title, ...parts]) => {
    const section = element("section");
    section.append(element("h3", title), ...parts);
    page.append(section);
  };
  if (field && optics) add([t("Theory and simulation"), resultsTable(state, field.meta.rows), ...rowNotes(state, field)]);
  if (numbers?.length) add([t("In numbers"), facts(numbers)]);
  sections.forEach(add);
  const special = isPulse(state) || Boolean(field?.meta.materials.some(([, , k]) => k > 1e-9));
  if (optics && (state.mode !== "bench" || field)) add(maxwell(state, special));
  if (field && optics) {
    add(gridSection(field.meta.report, isPulse(state)));
    if (state.mode !== "bench") add(sources(state, field));
  }
  const left = optics ? t("Photons one by one, very intense light, magnetic materials and the third dimension are not here.") : t("Defects in the insulator, the levels inside the channel, other leaks of the transistor and heat are not here. This is a teaching model, not a tool to design chips.");
  add([t("What this leaves out"), rich(left), button(t("See all the limits"), openLimits)]);
  host.replaceChildren(...page.childNodes);
}

function rowNotes(state, field) {
  const { rows } = field.meta;
  const notes = [];
  if (rows.some((row) => row.exact !== null) && rows.some((row) => row.key === "transmitted")) {
    notes.push(t("“Formula” is for an endless flat wave. “Exact, this beam” adds the formula over every direction inside the narrow beam of the picture, so it is the one to compare."));
  }
  if (state.mode === "bench") {
    notes.push(t("Rays and waves need not agree. Rays do not interfere, so between two flat faces they miss the echoes that add up or cancel, and the brightest point of a wide focus sits closer to the lens than where rays cross."));
  }
  if (materials.get(own(state).rod)?.metal && sceneOf(state) === "cylinder" && own(state).polarisation === "p") {
    notes.push(t("A round metal drawn with square cells has small steps, and with this polarisation they absorb too much light. The error shrinks with the fine grid."));
  }
  return notes.map((text) => rich(text, "p", "hint"));
}

export function comparison(host, panes) {
  const ready = panes.filter((pane) => pane.fresh && !pane.special);
  if (ready.length < 2) return host.replaceChildren();
  const described = panes.map((pane) => new Map(pane.field.meta.rows.map((row) => [describeRow(pane.state, row).label, describeRow(pane.state, row).simulated])));
  const labels = [...new Set(described.flatMap((rows) => [...rows.keys()]))].filter((label) => described.some((rows) => rows.get(label)));
  const table = element("table", undefined, "versus");
  const head = element("tr");
  head.append(element("th", ""), ...panes.map((pane) => element("th", viewTitle(pane.state))));
  table.append(head);
  for (const label of labels) {
    const row = element("tr");
    row.append(element("td", label), ...described.map((rows) => element("td", rows.get(label) || "–")));
    table.append(row);
  }
  return host.replaceChildren(element("h3", t("Both simulations")), table);
}
