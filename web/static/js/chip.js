import { getBuffers, getJson } from "./api.js";
import { chips, insulators, palettes, silicon } from "./boot.js";
import { element, fixed, powerOfTen } from "./format.js";
import { t } from "./i18n.js";
import { COLOURS, lineChart, chartFrame } from "./plots.js";
import { own, viewParams } from "./state.js";

const FRAME = 38;
const WAIT = 24;
const STILL_REACH = 4.8;
const STILL_COLUMNS = 640;
const HALF_SQUARE = 0.0380998212;
const HBAR = 0.658211957;
const ROWS = 170;
const TICK = 0.02;
const FALL = 850;
const MOST_DOTS = 420;
const MOST_SHOWN = 70;
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const FONT = '"Segoe UI", Inter, system-ui, "Liberation Sans", sans-serif';

export const insulatorOf = (state) => insulators.get(own(state).insulator);
export const equivalentOf = (state) => (own(state).thickness * insulators.get("sio2").permittivity) / insulatorOf(state).permittivity;
export const chipTitle = (state) => {
  const { thickness, insulator, scene } = own(state);
  const values = { nm: thickness, name: insulators.get(insulator).name.split(", ")[1] };
  return scene === "electron" ? t("One electron against {nm} nm of {name}", values) : t("Leakage through {nm} nm of {name}", values);
};

export function randomFrom(seed) {
  let state = (seed * 2654435761) >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

export const amperes = (value) => withUnit(value, "A");
export function withUnit(value, unit) {
  if (value === 0) return `0 ${unit}`;
  const steps = [[1, ""], [1e-3, "m"], [1e-6, "µ"], [1e-9, "n"], [1e-12, "p"], [1e-15, "f"], [1e-18, "a"]];
  const found = steps.find(([size]) => value >= size);
  if (!found || value >= 1e4) return `${powerOfTen(value)} ${unit}`;
  return `${Number((value / found[0]).toPrecision(3))} ${found[1]}${unit}`;
}

export const density = (value) => (value >= 0.01 && value < 1e5 ? Number(value.toPrecision(3)).toLocaleString("en-US") : powerOfTen(value));

function twin({ node, equivalent, current }) {
  const same = chips.filter((other) => other.equivalent === equivalent && other.current === current);
  return same[0].node === node ? same.map((other) => other.node.replace(" nm", "")).join(", ") + " nm" : "";
}

export function leakageChart(state, data) {
  const { insulator, voltage } = own(state);
  const name = insulators.get(insulator).name.split(", ")[1];
  const series = [{ name: `${name}, ${voltage} V`, x: data.x, y: data.mine, colour: COLOURS.orange }];
  if (insulator !== "sio2") series.push({ name: `SiO₂, ${voltage} V`, x: data.x, y: data.usual, colour: COLOURS.grey, dash: true });
  const dots = chips.map((chip) => ({ x: chip.equivalent, y: chip.current, colour: chip.insulator === "sio2" ? COLOURS.blue : COLOURS.green, label: twin(chip), under: chip.insulator !== "sio2" }));
  dots.push({ x: data.equivalent, y: data.density, colour: "#ffffff" });
  return {
    title: t("Leakage by thickness"),
    xLabel: t("thickness, or the SiO₂ thickness with the same capacitance, nm"),
    yLabel: "A/cm²",
    series,
    dots,
    low: 0.5,
    high: 4,
    log: true,
    floor: 1e-10,
    top: 1e6,
    marker: data.equivalent,
    pick: "equivalent",
  };
}

export function electronChart(data) {
  const { times, beyond, inside } = data.meta;
  const floor = 10 ** Math.floor(Math.log10(Math.max(1e-300, 0.05 * Math.max(...beyond))));
  return {
    title: t("Chance of finding the electron"),
    xLabel: t("time, fs"),
    series: [
      { name: t("Beyond the insulator"), x: times, y: beyond, colour: COLOURS.orange },
      { name: t("Inside the insulator"), x: times, y: inside, colour: COLOURS.blue },
    ],
    low: 0,
    high: times.at(-1),
    log: true,
    floor,
    top: 1,
  };
}

export class Chip {
  constructor(pane, { onPick }) {
    Object.assign(this, { pane, onPick });
    this.sheet = document.createElement("canvas");
    this.side = element("div", undefined, "side-chart");
    this.reading = element("dl", undefined, "reading-box");
    pane.view.append(this.side);
    pane.box.append(this.reading);
    new ResizeObserver(() => this.drawSide()).observe(this.side);
    this.loading = false;
    this.waiting = null;
  }

  async load(state) {
    if (this.loading) {
      this.waiting = structuredClone(state);
      return;
    }
    this.loading = true;
    const wanted = structuredClone(state);
    const { scene } = own(wanted);
    try {
      const params = viewParams(wanted, { look: false });
      const data = scene === "electron" ? await getBuffers("api/electron", params, `${this.pane.slot}-electron`) : await getJson("api/leakage", params);
      if (scene === "electron") this.prepare(data);
      Object.assign(this, { data, kind: scene, shown: wanted, problem: null, still: false });
      this.restart();
      this.drawSide();
    } catch (error) {
      Object.assign(this, { data: null, problem: error.message });
    }
    this.loading = false;
    const next = this.waiting;
    this.waiting = null;
    if (next) await this.load(next);
  }

  async sketch(state) {
    if (own(state).scene === "leakage") {
      await this.load(state);
      return;
    }
    const wanted = structuredClone(state);
    const { thickness, voltage, packet } = own(wanted);
    const { barrier } = insulatorOf(wanted);
    const reach = STILL_REACH * packet;
    const x = Array.from({ length: STILL_COLUMNS }, (_, n) => ((n + 0.5) / STILL_COLUMNS) * (2 * reach + thickness) - reach);
    const potential = x.map((nm) => (nm < 0 ? 0 : nm > thickness ? -voltage : barrier - (voltage * nm) / thickness));
    this.level = new Float32Array(STILL_COLUMNS).fill(-60);
    this.phase = new Float32Array(STILL_COLUMNS);
    this.floor = -6;
    Object.assign(this, { data: { meta: { x, times: [0], potential } }, kind: "electron", shown: wanted, problem: null, still: true });
    this.restart();
    this.drawSide();
  }

  prepare({ meta, arrays }) {
    const { re, im } = arrays;
    this.size = re.length;
    this.level = new Float32Array(re.length);
    this.phase = new Float32Array(re.length);
    for (let n = 0; n < re.length; n += 1) {
      this.level[n] = Math.log10(Math.max(1e-36, re[n] ** 2 + im[n] ** 2));
      this.phase[n] = Math.atan2(im[n], re[n]);
    }
    this.floor = clamp(Math.floor(Math.log10(Math.max(1e-30, meta.crossed))) - 3, -24, -6);
  }

  restart() {
    this.started = null;
    this.tally = 0;
    this.elapsed = 0;
    this.falling = [];
    const { seed = 1 } = this.shown ? own(this.shown) : {};
    this.random = randomFrom(seed);
    const place = randomFrom(seed + 77);
    this.place = place;
    this.owed = 0;
    this.crowd = Array.from({ length: MOST_DOTS }, () => ({ x: place(), y: place(), phase: 6.28 * place(), pace: 0.4 + place() }));
    this.next = undefined;
  }

  draw(pen, width, height, clock) {
    if (!this.data) return;
    pen.fillStyle = "#070a11";
    pen.fillRect(0, 0, width, height);
    if (this.started === null) {
      this.started = clock;
      this.before = clock;
    }
    if (this.kind === "electron") this.drawElectron(pen, width, height, clock - this.started);
    else this.drawTransistor(pen, width, height, clock);
  }

  show(rows) {
    const key = JSON.stringify(rows);
    if (key === this.written) return;
    this.written = key;
    this.reading.replaceChildren(
      ...rows.map(([name, value]) => {
        const cell = element("div");
        cell.append(element("dt", name), element("dd", value));
        return cell;
      }),
    );
  }

  drawElectron(pen, width, height, clock) {
    const { meta } = this.data;
    const { x, times, potential } = meta;
    const columns = x.length;
    const at = Math.min(times.length - 1, Math.floor(clock / FRAME) % (times.length + WAIT));
    this.at = at;
    const { thickness, voltage, energy, packet, scale } = own(this.shown);
    const upper = Math.round(0.6 * height);
    const span = x[columns - 1] - x[0];
    const across = (nm) => ((nm - x[0]) / span) * width;
    const rowsNm = (upper / width) * span;

    const image = new ImageData(columns, ROWS);
    const [above, below] = palettes[this.pane.state.view.palette].map((hex) => [1, 3, 5].map((n) => parseInt(hex.slice(n, n + 2), 16)));
    const spreadRate = HALF_SQUARE / (silicon.mass * HBAR * packet * packet);
    const late = times[at] * spreadRate;
    const widened = 1 + late * late;
    for (let j = 0; j < ROWS; j += 1) {
      const y = ((j + 0.5) / ROWS - 0.5) * rowsNm;
      const square = (y * y) / (4 * packet * packet * widened);
      const rowShape = Math.exp(-square) * widened ** -0.25;
      const rowPhase = square * late - 0.5 * Math.atan(late);
      for (let i = 0; i < columns; i += 1) {
        const from = at * columns + i;
        const level = this.level[from];
        const wave = Math.cos(this.phase[from] + rowPhase);
        const strength = scale === "log" ? clamp(1 - level / this.floor, 0, 1) : Math.min(1, 1.3 * 10 ** (level / 2));
        const share = Math.min(1, 1.25 * strength * rowShape) * (0.3 + 0.7 * Math.sqrt(Math.abs(wave)));
        const colour = wave > 0 ? above : below;
        const inside = x[i] >= 0 && x[i] <= thickness;
        const ground = inside ? [58, 52, 66] : x[i] < 0 ? [13, 20, 33] : [22, 26, 36];
        const to = 4 * (j * columns + i);
        for (let c = 0; c < 3; c += 1) image.data[to + c] = ground[c] + (colour[c] - ground[c]) * share;
        image.data[to + 3] = 255;
      }
    }
    Object.assign(this.sheet, { width: columns, height: ROWS });
    this.sheet.getContext("2d").putImageData(image, 0, 0);
    pen.imageSmoothingEnabled = true;
    pen.imageSmoothingQuality = "high";
    pen.drawImage(this.sheet, 0, 0, width, upper);

    const [left, right] = [across(0), across(thickness)];
    pen.strokeStyle = "rgba(235,220,200,.75)";
    pen.lineWidth = 1.2;
    for (const edge of [left, right]) {
      pen.beginPath();
      pen.moveTo(edge, 0);
      pen.lineTo(edge, upper);
      pen.stroke();
    }
    const name = insulatorOf(this.shown).name.split(", ")[1];
    pen.font = `600 14px ${FONT}`;
    pen.textAlign = "center";
    pen.fillStyle = "#c8d3e6";
    const row = upper - 14;
    pen.fillText(t("Silicon, the channel"), left / 2, row);
    pen.fillText(t("The gate"), (right + width) / 2, row);
    pen.fillStyle = "#ffe0b0";
    const label = `${name}, ${thickness} nm`;
    const wide = pen.measureText(label).width + 14;
    pen.fillStyle = "rgba(20,18,26,.82)";
    pen.fillRect((left + right) / 2 - wide / 2, row - 40, wide, 22);
    pen.fillStyle = "#ffe0b0";
    pen.fillText(label, (left + right) / 2, row - 24);

    const top = Math.max(...potential, energy) + 0.35;
    const bottom = Math.min(0, -voltage) - 0.25;
    const base = height - 40;
    const start = upper + 26;
    const up = (eV) => base - ((eV - bottom) / (top - bottom)) * (base - start);
    pen.fillStyle = "#0b101b";
    pen.fillRect(0, upper, width, height - upper);
    const height0 = insulatorOf(this.shown).barrier;
    const edgePath = () => {
      pen.beginPath();
      pen.moveTo(0, up(0));
      pen.lineTo(left, up(0));
      pen.lineTo(left, up(height0));
      pen.lineTo(right, up(height0 - voltage));
      pen.lineTo(right, up(-voltage));
      pen.lineTo(width, up(-voltage));
    };
    edgePath();
    pen.lineTo(width, base);
    pen.lineTo(0, base);
    pen.closePath();
    pen.fillStyle = "rgba(120,110,135,.32)";
    pen.fill();
    edgePath();
    pen.strokeStyle = "#cbbfae";
    pen.lineWidth = 1.8;
    pen.stroke();
    pen.setLineDash([6, 5]);
    pen.strokeStyle = "#ffd479";
    pen.lineWidth = 1.3;
    pen.beginPath();
    pen.moveTo(0, up(energy));
    pen.lineTo(width, up(energy));
    pen.stroke();
    pen.setLineDash([]);
    pen.beginPath();
    const tall = 0.85 * (base - start);
    for (let i = 0; i < columns; i += 1) {
      const level = this.level[at * columns + i];
      const share = scale === "log" ? clamp(1 - level / this.floor, 0, 1.12) : Math.min(1.12, 0.45 * 10 ** level);
      pen[i ? "lineTo" : "moveTo"](across(x[i]), base - share * tall);
    }
    pen.strokeStyle = palettes[this.pane.state.view.palette][0];
    pen.lineWidth = 2;
    if (!this.still) pen.stroke();
    pen.font = `12.5px ${FONT}`;
    pen.textAlign = "left";
    pen.fillStyle = "#ffd479";
    const under = energy > height0 - 0.4 ? 15 : -6;
    pen.fillText(t("energy of the electron, {eV} eV", { eV: energy }), 14, up(energy) + under);
    pen.fillStyle = "#cbbfae";
    pen.fillText(t("height of the wall, {eV} eV", { eV: height0 }), right + 10, Math.max(start + 4, up(height0) + 4));
    if (this.still) return this.show([[t("Time"), "–"], [t("Already across"), "–"], [t("Crosses in the end"), "–"], [t("That is one in"), "–"]]);
    pen.fillStyle = "#8fa0ba";
    pen.fillText(scale === "log" ? t("Blue line: chance of finding it there, from 1 down to 10{power}", { power: powerOfTen(10 ** this.floor).slice(2) }) : t("Blue line: chance of finding it there"), 14, height - 14);
    this.show([
      [t("Time"), `${fixed(times[at], 1)} fs`],
      [t("Already across"), chance(meta.beyond[at])],
      [t("Crosses in the end"), chance(meta.crossed)],
      [t("That is one in"), Math.round(1 / meta.crossed) < 1e6 ? Number((1 / meta.crossed).toPrecision(3)).toLocaleString("en-US") : powerOfTen(1 / meta.crossed)],
    ]);
    return undefined;
  }

  drawTransistor(pen, width, height, clock) {
    const { gate, thickness, insulator, pace } = own(this.shown);
    const { rate, waiting, current, density: flow, power } = this.data;
    const passed = clock - this.before;
    this.before = clock;
    this.leak(rate * Number(pace) * 1e-12, passed / 1000, clock);

    const below = this.side.offsetWidth > 0 && this.side.offsetTop > 0.3 * height;
    const beside = this.side.offsetWidth && !below ? this.side.offsetWidth + 30 : 0;
    if (below) height = this.side.offsetTop;
    const room = width - beside;
    const scale = (0.6 * room) / gate;
    const left = 0.2 * room;
    const right = left + gate * scale;
    const layer = Math.max(2, thickness * scale);
    const surface = Math.round((below ? 0.74 : 0.56) * height + layer / 2);
    const oxideTop = surface - layer;
    const gateTop = Math.max(64, oxideTop - (below ? 0.2 : 0.3) * height);
    const doped = Math.min(0.2 * height, 0.3 * gate * scale);

    pen.fillStyle = "#121b2b";
    pen.fillRect(0, surface, room, height - surface);
    for (const [from, to, bend] of [[0, left + 0.03 * room, 1], [right - 0.03 * room, room, -1]]) {
      pen.fillStyle = "#214062";
      pen.beginPath();
      pen.moveTo(from, surface);
      pen.lineTo(to, surface);
      if (bend > 0) {
        pen.quadraticCurveTo(to, surface + doped, to - 40, surface + doped);
        pen.lineTo(from, surface + doped);
      } else {
        pen.lineTo(to, surface + doped);
        pen.lineTo(from + 40, surface + doped);
        pen.quadraticCurveTo(from, surface + doped, from, surface);
      }
      pen.fill();
    }
    const metal = pen.createLinearGradient(0, gateTop, 0, oxideTop);
    metal.addColorStop(0, "#3a4252");
    metal.addColorStop(1, "#4b5568");
    pen.fillStyle = metal;
    pen.fillRect(left, gateTop, right - left, oxideTop - gateTop);
    pen.fillStyle = insulator === "sio2" ? "#c98f5a" : "#5fa58d";
    pen.fillRect(left, oxideTop, right - left, layer);

    pen.font = `600 14px ${FONT}`;
    pen.textAlign = "center";
    pen.fillStyle = "#dbe4f2";
    pen.fillText(t("The gate"), (left + right) / 2, gateTop + 24);
    pen.fillText(t("Source"), left / 2, surface + doped / 2 + 5);
    pen.fillText(t("Drain"), (right + room) / 2, surface + doped / 2 + 5);
    pen.fillStyle = "#8fa0ba";
    pen.fillText(t("Silicon, the channel"), (left + right) / 2, surface + Math.min(74, 0.14 * height));
    pen.textAlign = "left";
    pen.fillStyle = insulator === "sio2" ? "#f1c493" : "#a5dcc8";
    const wall = `${insulators.get(insulator).name.split(", ")[1]} ${thickness} nm`;
    const tight = right + 12 + pen.measureText(wall).width > room;
    pen.textAlign = tight ? "right" : "left";
    pen.fillText(wall, tight ? room - 6 : right + 8, tight ? Math.min(surface, oxideTop) - 8 : oxideTop + layer / 2 + 5);
    pen.textAlign = "left";

    const crowd = Math.min(MOST_DOTS, Math.round(waiting));
    pen.fillStyle = "#6fc3ff";
    for (let n = 0; n < crowd; n += 1) {
      const { x, y, phase, pace: own_ } = this.crowd[n];
      const sway = 0.012 * Math.sin(phase + (clock / 1000) * own_ * 2);
      const px = left + clamp(x + sway, 0, 1) * (right - left);
      const py = surface + 5 + y * y * 26 + 2 * Math.cos(phase + (clock / 700) * own_);
      pen.beginPath();
      pen.arc(px, py, 2.2, 0, 2 * Math.PI);
      pen.fill();
    }
    this.falling = this.falling.filter(({ born }) => clock - born < FALL * 1.6);
    for (const { x, reach, born } of this.falling) {
      const share = clamp((clock - born) / FALL, 0, 1);
      const px = left + x * (right - left);
      const from = surface + 6;
      const to = oxideTop - 14 - reach * 0.7 * (oxideTop - gateTop - 50);
      const py = from + (to - from) * share;
      const fade = clamp(2.67 - (clock - born) / (0.6 * FALL), 0, 1);
      const tail = pen.createLinearGradient(0, py, 0, py + 46);
      tail.addColorStop(0, `rgba(255,214,110,${0.85 * fade})`);
      tail.addColorStop(1, "rgba(255,214,110,0)");
      pen.fillStyle = tail;
      pen.fillRect(px - 1.4, py, 2.8, Math.min(46, from - py));
      pen.fillStyle = `rgba(255,232,160,${fade})`;
      pen.beginPath();
      pen.arc(px, py, 3.6, 0, 2 * Math.PI);
      pen.fill();
    }
    pen.fillStyle = "#dbe4f2";
    const ruler = [1, 2, 5, 10, 20, 50, 100].filter((nm) => nm * scale <= 140).pop() ?? 1;
    const line = height - (below ? 20 : Math.max(74, this.pane.caption.offsetHeight + 44));
    pen.fillRect(18, line, ruler * scale, 3);
    pen.font = `12.5px ${FONT}`;
    pen.fillText(`${ruler} nm`, 18, line + 18);
    if (this.pane.exporting && this.side.offsetWidth) this.paintChart(pen);
    this.show([
      [t("Time simulated"), withUnit(this.elapsed * Number(pace) * 1e-12, "s")],
      [t("Electrons lost"), this.tally < 1e6 ? this.tally.toLocaleString("en-US") : powerOfTen(this.tally)],
      [t("Current of this transistor"), amperes(current)],
      [t("Leakage"), `${density(flow)} A/cm²`],
      [t("Heat in 1 cm² of gates"), `${density(power)} W`],
    ]);
  }

  paintChart(pen) {
    const { title, xLabel, series, dots, low, high, floor, top, marker } = leakageChart(this.shown, this.data);
    const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = this.side;
    const [left, right] = [offsetLeft + 58, offsetLeft + offsetWidth - 18];
    const [upper, lower] = [offsetTop + 62, offsetTop + offsetHeight - 46];
    const across = (value) => left + ((value - low) / (high - low)) * (right - left);
    const down = (value) => upper + (Math.log10(top / value) / Math.log10(top / floor)) * (lower - upper);
    const write = (words, x, y, align = "left", colour = "#aebbd0") => {
      pen.textAlign = align;
      pen.fillStyle = colour;
      pen.fillText(words, x, y, offsetWidth - 24);
    };
    pen.save();
    pen.fillStyle = "#0f1522";
    pen.fillRect(offsetLeft, offsetTop, offsetWidth, offsetHeight);
    pen.lineWidth = 1;
    pen.strokeStyle = "#263145";
    pen.font = `11.5px ${FONT}`;
    pen.beginPath();
    for (let power = Math.log10(floor); power <= Math.log10(top); power += 2) {
      const y = down(10 ** power);
      pen.moveTo(left, y);
      pen.lineTo(right, y);
      write(powerOfTen(10 ** power).replace("1 × ", ""), left - 6, y + 4, "right");
    }
    for (const nm of [1, 2, 3, 4]) {
      pen.moveTo(across(nm), upper);
      pen.lineTo(across(nm), lower);
      write(`${nm}`, across(nm), lower + 16, "center");
    }
    pen.stroke();
    write(xLabel, (left + right) / 2 - 16, lower + 34, "center");
    write("A/cm²", left + 6, upper + 13);
    series.forEach(({ name, x, y, colour, dash }, n) => {
      write(name, right, offsetTop + 22 + 16 * n, "right", colour);
      pen.save();
      pen.beginPath();
      pen.rect(left, upper, right - left, lower - upper);
      pen.clip();
      pen.strokeStyle = colour;
      pen.lineWidth = 2;
      pen.setLineDash(dash ? [6, 4] : []);
      pen.beginPath();
      x.forEach((value, at) => pen.lineTo(across(value), down(Math.max(y[at], 1e-30))));
      pen.stroke();
      pen.restore();
    });
    pen.setLineDash([3, 3]);
    pen.strokeStyle = "#dbe4f2";
    pen.beginPath();
    pen.moveTo(across(marker), upper);
    pen.lineTo(across(marker), lower);
    pen.stroke();
    for (const { x, y, colour, label, under } of dots) {
      pen.beginPath();
      pen.arc(across(x), down(y), 4.5, 0, 2 * Math.PI);
      pen.fillStyle = colour;
      pen.fill();
      if (label) write(label, across(x) + (under ? 0 : 9), down(y) + (under ? 18 : -6), under ? "center" : "left", "#eef3fb");
    }
    pen.font = `600 13px ${FONT}`;
    write(title, offsetLeft + 14, offsetTop + 22, "left", "#eef3fb");
    pen.restore();
  }

  leak(perSecond, seconds, clock) {
    if (!(seconds > 0)) return;
    this.owed += Math.min(seconds, 1);
    let count = 0;
    while (this.owed >= TICK) {
      this.owed -= TICK;
      this.elapsed += TICK;
      count += this.crossings(perSecond);
    }
    this.tally += count;
    const fresh = Math.min(count, Math.ceil(MOST_SHOWN * seconds));
    for (let n = 0; n < fresh && this.falling.length < 2 * MOST_SHOWN; n += 1) this.falling.push({ x: this.place(), reach: this.place(), born: clock });
  }

  crossings(perSecond) {
    const expected = perSecond * TICK;
    let count = 0;
    if (expected > 400) {
      const bell = Math.sqrt(-2 * Math.log(1 - this.random())) * Math.cos(2 * Math.PI * this.random());
      count = Math.max(0, Math.round(expected + Math.sqrt(expected) * bell));
    } else if (perSecond > 0) {
      const gap = () => -Math.log(1 - this.random()) / perSecond;
      this.next ??= gap();
      while (this.next < this.elapsed) {
        count += 1;
        this.next += gap();
      }
    }
    return count;
  }

  drawSide() {
    const wanted = this.kind === "leakage" && this.data && this.pane.state?.mode === "chip";
    this.side.hidden = !wanted;
    if (!wanted) return;
    const plan = leakageChart(this.shown, this.data);
    const { figure, chart } = chartFrame(plan.title, plan.series);
    this.side.replaceChildren(figure);
    lineChart(chart, { name: plan.title, ...plan, onPick: (value) => this.onPick(value) });
  }

  charts() {
    if (!this.data || this.still) return [];
    return this.kind === "electron" ? [electronChart(this.data)] : [leakageChart(this.shown, this.data)];
  }
}

export function chance(value) {
  if (value >= 0.001) return `${Number((100 * value).toPrecision(3))} %`;
  return powerOfTen(value);
}
