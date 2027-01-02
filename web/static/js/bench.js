import { bench, materials, mostPieces, pieceRanges } from "./boot.js";
import { getJson } from "./api.js";
import { fixed } from "./format.js";
import { t } from "./i18n.js";
import { own, readPieces, viewParams, writePieces } from "./state.js";

const LIGHT_PER_SECOND = 7000;
const PULSE = 5.5;
const GRIP = 26;
const EDGE = 0.8;
const FAR = 60;
const FOOT = 84;
const FOCUS_FONT = '12.5px "Segoe UI", Inter, system-ui, "Liberation Sans", sans-serif';
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

export const NEW_PIECES = {
  convex: { key: "bk7", height: 10, form: 16 },
  concave: { key: "bk7", height: 8, form: 16 },
  half: { key: "bk7", height: 10, form: 12 },
  prism: { key: "sf11", height: 10, form: 30 },
  plate: { key: "bk7", height: 12, form: 2 },
};

export const isLens = (kind) => ["convex", "concave", "half"].includes(kind);

export function pieceName(kind) {
  return { convex: t("Convex lens"), concave: t("Concave lens"), half: t("Flat lens"), prism: t("Prism"), plate: t("Plate") }[kind];
}

export function fitPiece(piece) {
  const fitted = { ...piece };
  for (const [key, [low, high]] of Object.entries(pieceRanges)) fitted[key] = clamp(fitted[key], low, high);
  if (isLens(piece.kind)) fitted.form = clamp(fitted.form, Math.ceil(5.3 * fitted.height) / 10, 80);
  else if (piece.kind === "prism") fitted.form = clamp(fitted.form, 10, 90);
  else fitted.form = clamp(fitted.form, 0.3, 10);
  return fitted;
}

function halfWidth({ kind, height, form, tilt }) {
  const up = height / 2;
  const sag = form > up ? form - Math.sqrt(form * form - up * up) : up;
  const wide = { convex: sag, concave: sag + 0.25, half: sag, prism: up * 2 * Math.tan((form * Math.PI) / 360), plate: form / 2 }[kind];
  const turn = (tilt * Math.PI) / 180;
  return Math.abs(wide * Math.cos(turn)) + Math.abs(up * Math.sin(turn));
}

export function placePiece(piece) {
  const fitted = fitPiece(piece);
  const room = halfWidth(fitted) + 0.6;
  fitted.x = clamp(fitted.x, room, bench.length);
  return fitted;
}

export function addPiece(pieces, kind) {
  if (pieces.length >= mostPieces) return pieces;
  const right = Math.max(0, ...pieces.map((piece) => piece.x + halfWidth(piece)));
  const fresh = { kind, ...NEW_PIECES[kind], x: 0, y: 0, tilt: 0 };
  const room = halfWidth(fresh);
  fresh.x = Math.round(10 * Math.min(right + room + 1.5, bench.length - room - 1)) / 10;
  return [...pieces, placePiece(fresh)];
}

export function wavelengthColour(nm) {
  let [r, g, b] = [0, 0, 0];
  if (nm < 440) [r, b] = [(440 - nm) / 60, 1];
  else if (nm < 490) [g, b] = [(nm - 440) / 50, 1];
  else if (nm < 510) [g, b] = [1, (510 - nm) / 20];
  else if (nm < 580) [r, g] = [(nm - 510) / 70, 1];
  else if (nm < 645) [r, g] = [1, (645 - nm) / 65];
  else r = 1;
  if (nm > 780) [r, g, b] = [0.75, 0.35, 0.35];
  return [r, g, b].map((value) => Math.round(255 * clamp(0.12 + 0.88 * value, 0, 1)));
}

export class Bench {
  constructor(pane, { onPieces, onSelect }) {
    Object.assign(this, { pane, onPieces, onSelect, selected: 0, drag: null });
    this.layer = document.createElement("canvas");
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
    try {
      this.data = await getJson("api/rays", viewParams(wanted, { look: false }));
      this.extend();
      this.shown = wanted;
      this.problem = null;
    } catch (error) {
      this.problem = error.message;
      this.data = null;
    }
    this.stale = true;
    this.loading = false;
    const next = this.waiting;
    this.waiting = null;
    if (next) await this.load(next);
  }

  layout(width, height) {
    const scale = Math.min(width / (bench.length + EDGE), height / (2 * bench.half));
    return { scale, left: EDGE * scale, middle: height / 2 };
  }

  widthShown(width, height) {
    return (width - this.layout(width, height).left) / height;
  }

  extend() {
    for (const path of this.data.paths) {
      const [[x0, y0], [x1, y1, travelled]] = path.points.slice(-2);
      const length = Math.hypot(x1 - x0, y1 - y0);
      const leaves = x1 >= bench.length - 1e-3 || Math.abs(y1) >= bench.half - 1e-3;
      if (!leaves || !(length > 0)) continue;
      path.points[path.points.length - 1] = [x1 + (FAR * (x1 - x0)) / length, y1 + (FAR * (y1 - y0)) / length, travelled + FAR];
    }
  }

  toScreen([x, y], { scale, left, middle }) {
    return [left + x * scale, middle - y * scale];
  }

  handle(piece, place) {
    const turn = (piece.tilt * Math.PI) / 180;
    const [x, y] = this.toScreen([piece.x, piece.y], place);
    const reach = (piece.height / 2) * place.scale + GRIP;
    const up = [x - Math.sin(turn) * reach, y - Math.cos(turn) * reach];
    return up[1] < 14 ? [x + Math.sin(turn) * reach, y + Math.cos(turn) * reach, -1] : [...up, 1];
  }

  paintRays(pen, place, both) {
    const { paths } = this.data;
    const strongest = Math.max(...paths.map((path) => path.power[0]));
    const several = new Set(paths.map((path) => path.wavelength)).size;
    const thin = both ? 0.55 : 1;
    pen.globalCompositeOperation = both ? "source-over" : "lighter";
    pen.lineCap = "round";
    for (const { wavelength, main, points, power } of paths) {
      const colour = both ? [235, 245, 255] : wavelengthColour(wavelength);
      power.forEach((value, n) => {
        const strength = Math.sqrt(value / strongest);
        pen.strokeStyle = `rgba(${colour},${clamp(strength * (several > 1 ? 0.42 : 0.62) * thin * (main ? 1 : 0.8), 0.03, 1)})`;
        pen.lineWidth = Math.max(1, (main ? 0.05 : 0.03) * place.scale);
        pen.beginPath();
        pen.moveTo(...this.toScreen(points[n], place));
        pen.lineTo(...this.toScreen(points[n + 1], place));
        pen.stroke();
      });
    }
    pen.globalCompositeOperation = "source-over";
  }

  paintPulses(pen, place, clock) {
    const { paths } = this.data;
    const run = (clock * PULSE * 1000) / LIGHT_PER_SECOND;
    const strongest = Math.max(...paths.map((path) => path.power[0]));
    pen.globalCompositeOperation = "lighter";
    const size = Math.max(1.3, 0.075 * place.scale);
    for (const { wavelength, points, power } of paths) {
      const end = points.at(-1)[2];
      const start = points[0][2];
      const colour = wavelengthColour(wavelength);
      const first = start + ((((run - start) % PULSE) + PULSE) % PULSE);
      let n = 0;
      for (let at = first; at < end; at += PULSE) {
        if (at > run) break;
        while (n < power.length - 1 && points[n + 1][2] < at) n += 1;
        const [a, b] = [points[n], points[n + 1]];
        const share = (at - a[2]) / (b[2] - a[2] || 1);
        const [x, y] = this.toScreen([a[0] + share * (b[0] - a[0]), a[1] + share * (b[1] - a[1])], place);
        pen.fillStyle = `rgba(${colour},${clamp(1.1 * Math.sqrt(power[n] / strongest), 0.1, 1)})`;
        pen.beginPath();
        pen.arc(x, y, size, 0, 2 * Math.PI);
        pen.fill();
      }
    }
    pen.globalCompositeOperation = "source-over";
  }

  trace(pen, outline, place) {
    pen.beginPath();
    outline.forEach((point, n) => pen[n ? "lineTo" : "moveTo"](...this.toScreen(point, place)));
    pen.closePath();
  }

  paintPieces(pen, place, over) {
    this.data.outlines.forEach((outline, n) => {
      this.trace(pen, outline, place);
      const index = this.data.indices[n];
      if (!over) {
        pen.fillStyle = `rgba(120,165,225,${clamp(0.32 * (index - 1), 0.07, 0.4)})`;
        pen.fill();
      }
      pen.strokeStyle = over ? "rgba(214,228,248,.55)" : "rgba(170,200,240,.75)";
      pen.lineWidth = 1.2;
      pen.stroke();
    });
  }

  paintLamp(pen, place) {
    const { lamp, beam, angle } = own(this.shown);
    const turn = (angle * Math.PI) / 180;
    const [x, y] = this.toScreen([0, 0], place);
    pen.fillStyle = "#fff6d8";
    if (lamp === "point") {
      pen.beginPath();
      pen.arc(x, y, 5, 0, 2 * Math.PI);
      pen.fill();
      return;
    }
    const half = (beam / 2 / Math.cos(turn)) * place.scale;
    pen.fillRect(x - 5, y - half, 4, 2 * half);
  }

  paintFocus(pen, place, width, height) {
    const { angle, lamp, pieces } = own(this.pane.state);
    const straight = readPieces(pieces).every(({ kind, y, tilt }) => kind !== "prism" && y === 0 && tilt === 0);
    if (!straight || (lamp !== "point" && angle !== 0)) return;
    const readings = this.data.readings.filter(({ focus }) => focus && focus < bench.length - 1.5);
    if (!readings.length) return;
    const chosen = readings.length > 1 ? [readings[0], readings.at(-1)] : readings;
    const several = chosen.length > 1;
    const names = [t("Blue"), t("Red")];
    const lines = chosen.map(({ focus, wavelength }, n) => ({
      colour: `rgb(${wavelengthColour(wavelength).map((value) => Math.round(110 + 0.57 * value))})`,
      text: several ? t("{colour}, {nm} nm: focus at {um} µm", { colour: names[n], nm: wavelength, um: fixed(focus, 1) }) : t("Focus at {um} µm, {nm} nm", { nm: wavelength, um: fixed(focus, 1) }),
    }));
    const note = several ? [t("Two focuses, and both are right:"), t("glass bends blue more than red.")] : [];
    pen.font = FOCUS_FONT;
    const wide = 34 + Math.max(...lines.map(({ text }) => pen.measureText(text).width), ...note.map((text) => pen.measureText(text).width));
    const high = 14 + 18 * (lines.length + note.length);
    const spots = chosen.map(({ focus }) => this.toScreen([focus, 0], place));
    const centre = spots.reduce((sum, [x]) => sum + x, 0) / spots.length;
    const left = clamp(centre - wide / 2, 8, Math.max(8, width - wide - 8));
    const edges = [left, left + wide].map((x) => (x - place.left) / place.scale);
    const top = Math.min(place.middle + this.reachBetween(...edges) * place.scale + 16, height - high - FOOT);
    spots.forEach(([x, y], n) => {
      pen.strokeStyle = lines[n].colour;
      pen.lineWidth = 1.4;
      pen.beginPath();
      pen.moveTo(x, y - 9);
      pen.lineTo(x, top);
      pen.stroke();
    });
    pen.fillStyle = "rgba(15,21,34,.93)";
    pen.strokeStyle = "#263147";
    pen.lineWidth = 1;
    pen.beginPath();
    pen.roundRect(left, top, wide, high, 8);
    pen.fill();
    pen.stroke();
    pen.textAlign = "left";
    lines.forEach(({ colour, text }, n) => {
      const y = top + 20 + 18 * n;
      pen.fillStyle = colour;
      pen.beginPath();
      pen.arc(left + 14, y - 4, 4, 0, 2 * Math.PI);
      pen.fill();
      pen.fillStyle = "#e8edf5";
      pen.fillText(text, left + 24, y);
    });
    pen.fillStyle = "#a3b0c5";
    note.forEach((text, n) => pen.fillText(text, left + 10, top + 20 + 18 * (lines.length + n)));
  }

  reachBetween(from, to) {
    let reach = 0;
    for (const { main, points } of this.data.paths) {
      if (!main) continue;
      for (let n = 1; n < points.length; n += 1) {
        const [[x0, y0], [x1, y1]] = [points[n - 1], points[n]];
        if (x1 <= from || x0 >= to || x1 <= x0) continue;
        for (const x of [Math.max(from, x0), Math.min(to, x1)]) reach = Math.max(reach, Math.abs(y0 + ((y1 - y0) * (x - x0)) / (x1 - x0)));
      }
    }
    return reach;
  }

  paintGrips(pen, place) {
    const piece = readPieces(own(this.pane.state).pieces)[this.selected];
    const outline = this.data.outlines[this.selected];
    if (!piece || !outline || this.pane.exporting) return;
    pen.strokeStyle = "#ffd479";
    pen.lineWidth = 1.8;
    pen.setLineDash([6, 4]);
    this.trace(pen, outline, place);
    pen.stroke();
    pen.setLineDash([]);
    const [x, y] = this.handle(piece, place);
    pen.beginPath();
    pen.arc(x, y, 8, 0, 2 * Math.PI);
    pen.fillStyle = "#16202f";
    pen.fill();
    pen.stroke();
    pen.beginPath();
    pen.arc(x, y, 3.4, -0.6, 3.9);
    pen.stroke();
  }

  draw(pen, width, height, clock) {
    const place = this.layout(width, height);
    this.place = place;
    if (!this.data) return;
    const { view } = own(this.pane.state);
    const lit = this.pane.live;
    const size = `${width}x${height}x${pen.getTransform().a}x${view}x${lit}x${this.pane.fresh}`;
    if (this.stale || this.size !== size) {
      this.stale = false;
      this.size = size;
      const zoom = pen.getTransform().a;
      Object.assign(this.layer, { width: Math.round(width * zoom), height: Math.round(height * zoom) });
      const base = this.layer.getContext("2d");
      base.setTransform(zoom, 0, 0, zoom, 0, 0);
      base.clearRect(0, 0, width, height);
      this.paintPieces(base, place, view !== "rays" && this.pane.fresh);
      if (lit && view !== "waves" && this.data.paths.length) this.paintRays(base, place, view === "both");
      this.paintLamp(base, place);
      if (lit && view !== "waves") this.paintFocus(base, place, width, height);
    }
    pen.drawImage(this.layer, 0, 0, width, height);
    if (lit && view === "rays") this.paintPulses(pen, place, clock);
    this.paintGrips(pen, place);
  }

  pick(x, y) {
    if (!this.data || !this.place) return null;
    const pieces = readPieces(own(this.pane.state).pieces);
    const chosen = pieces[this.selected];
    if (chosen) {
      const [hx, hy, way] = this.handle(chosen, this.place);
      if (Math.hypot(x - hx, y - hy) < 15) return { at: this.selected, turn: true, way };
    }
    const { scale, left, middle } = this.place;
    const [bx, by] = [(x - left) / scale, (middle - y) / scale];
    const slack = 0.35;
    for (let n = pieces.length - 1; n >= 0; n -= 1) {
      const piece = pieces[n];
      const turn = (-piece.tilt * Math.PI) / 180;
      const [dx, dy] = [bx - piece.x, by - piece.y];
      const [u, v] = [dx * Math.cos(turn) - dy * Math.sin(turn), dx * Math.sin(turn) + dy * Math.cos(turn)];
      const wide = halfWidth({ ...piece, tilt: 0 });
      if (Math.abs(u) < wide + slack && Math.abs(v) < piece.height / 2 + slack) return { at: n, from: [bx - piece.x, by - piece.y] };
    }
    return null;
  }

  down(x, y) {
    const found = this.pick(x, y);
    this.select(found ? found.at : -1);
    this.drag = found;
    return Boolean(found);
  }

  select(at) {
    if (at === this.selected) return;
    this.selected = at;
    this.onSelect();
  }

  move(x, y) {
    if (!this.drag) return this.pick(x, y) ? "grab" : "default";
    const { scale, left, middle } = this.place;
    const pieces = readPieces(own(this.pane.state).pieces);
    const piece = pieces[this.drag.at];
    if (!piece) return "default";
    if (this.drag.turn) {
      const [cx, cy] = this.toScreen([piece.x, piece.y], this.place);
      const way = this.drag.way;
      const angle = (Math.atan2(-(x - cx) * way, -(y - cy) * way) * 180) / Math.PI;
      piece.tilt = Math.abs(angle) < 2 ? 0 : Math.round(angle);
    } else {
      piece.x = Math.round(10 * ((x - left) / scale - this.drag.from[0])) / 10;
      const y0 = Math.round(10 * ((middle - y) / scale - this.drag.from[1])) / 10;
      piece.y = Math.abs(y0) < 0.3 ? 0 : y0;
    }
    pieces[this.drag.at] = placePiece(piece);
    this.onPieces(writePieces(pieces));
    return "grabbing";
  }

  up() {
    this.drag = null;
  }

  key(event) {
    const pieces = readPieces(own(this.pane.state).pieces);
    const piece = pieces[this.selected];
    if (!piece) return false;
    const step = event.shiftKey ? 1 : 0.1;
    const moves = { ArrowLeft: ["x", -step], ArrowRight: ["x", step], ArrowUp: ["y", step], ArrowDown: ["y", -step], "[": ["tilt", 1], "]": ["tilt", -1] };
    if (event.key === "Delete" || event.key === "Backspace") {
      pieces.splice(this.selected, 1);
      this.selected = Math.min(this.selected, pieces.length - 1);
    } else if (moves[event.key]) {
      const [key, change] = moves[event.key];
      piece[key] = Math.round(10 * (piece[key] + change)) / 10;
      pieces[this.selected] = placePiece(piece);
    } else return false;
    this.onPieces(writePieces(pieces));
    return true;
  }
}

export const benchTitle = (state) => {
  const pieces = readPieces(own(state).pieces);
  if (!pieces.length) return t("Empty bench");
  if (pieces.length === 1) return `${pieceName(pieces[0].kind)}, ${materials.get(pieces[0].key).name}`;
  return t("{n} pieces on the bench", { n: pieces.length });
};
