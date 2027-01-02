import { calm, choices, defaults, isWhole, mostFilms, mostPieces, ranges } from "./boot.js";

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

export function readFilms(text) {
  return text
    .split(";")
    .map((part) => part.split(":"))
    .filter(([key, nm]) => choices.layers.exit.includes(key) && Number(nm) > 0)
    .slice(0, mostFilms)
    .map(([key, nm]) => ({ key, nm: clamp(Number(nm), 1, 5000) }));
}

export const writeFilms = (films) => films.map(({ key, nm }) => `${key}:${nm}`).join(";");
export function readPieces(text) {
  return text
    .split(";")
    .map((part) => part.split(":"))
    .filter((parts) => parts.length === 7 && choices.bench.piece_kind.includes(parts[0]) && choices.bench.piece_material.includes(parts[1]) && parts.slice(2).every((part) => part !== "" && Number.isFinite(Number(part))))
    .slice(0, mostPieces)
    .map(([kind, key, ...numbers]) => {
      const [x, y, height, form, tilt] = numbers.map(Number);
      return { kind, key, x, y, height, form, tilt };
    });
}

export const writePieces = (pieces) => pieces.map(({ kind, key, x, y, height, form, tilt }) => [kind, key, ...[x, y, height, form, tilt].map((value) => Number(value.toFixed(2)))].join(":")).join(";");
export const own = (state) => state[state.mode];
export const sceneOf = (state) => own(state).scene ?? state.mode;

export function freshState() {
  const state = { mode: "bench", ...structuredClone(defaults) };
  if (calm) state.view.moving = false;
  return state;
}

export function tidy(state) {
  for (const group of Object.keys(defaults)) {
    const limits = ranges[group === "view" ? "look" : group];
    for (const [key, [low, high]] of Object.entries(limits)) {
      const value = clamp(state[group][key], low, high);
      state[group][key] = isWhole(group, key) ? Math.round(value) : Number(value.toPrecision(8));
    }
  }
  const { waves } = state;
  if (waves.count > 1) waves.spacing = Math.max(waves.spacing, waves.width + 50);
  waves.curvature = Math.max(waves.curvature, Math.ceil(5.3 * waves.aperture) / 10);
  state.layers.films = writeFilms(readFilms(state.layers.films));
  state.bench.pieces = writePieces(readPieces(state.bench.pieces));
}

function readGroup(saved, allowed, target, usual) {
  for (const [key, fallback] of Object.entries(usual)) {
    const text = saved.get(key);
    if (text === null) continue;
    if (allowed[key]) target[key] = allowed[key].includes(text) ? text : fallback;
    else if (typeof fallback === "boolean") target[key] = text === "true";
    else if (typeof fallback === "number") target[key] = Number.isFinite(Number(text)) ? Number(text) : fallback;
    else target[key] = text;
  }
}

export function applyLink(state, link) {
  const saved = new URLSearchParams(link);
  const usual = freshState();
  const mode = saved.get("mode");
  state.mode = defaults[mode] && mode !== "view" ? mode : "bench";
  Object.assign(state[state.mode], usual[state.mode]);
  state.view.show = usual.view.show;
  readGroup(saved, choices[state.mode], state[state.mode], defaults[state.mode]);
  readGroup(saved, choices.look, state.view, defaults.view);
  tidy(state);
}

export function viewParams(state, { look = true } = {}) {
  const saved = { mode: state.mode };
  for (const group of look ? [state.mode, "view"] : [state.mode]) {
    for (const [key, usual] of Object.entries(defaults[group])) {
      if (String(state[group][key]) !== String(usual)) saved[key] = String(state[group][key]);
    }
  }
  return saved;
}

const NOT_WAVES = ["view", "light", "reflections", "rays"];

export function physicsKey(state) {
  const params = viewParams(state, { look: false });
  if (state.mode === "bench") for (const key of NOT_WAVES) delete params[key];
  return JSON.stringify(params);
}

export const showsWaves = (state) => state.mode !== "chip" && (state.mode !== "bench" || state.bench.view !== "rays");

export function readHash(hash) {
  const [first, second] = [freshState(), freshState()];
  second.view = first.view;
  const mine = new URLSearchParams();
  const other = new URLSearchParams();
  for (const [key, value] of new URLSearchParams(hash.replace(/^#/, ""))) {
    if (key.startsWith("b.")) other.set(key.slice(2), value);
    else mine.set(key, value);
  }
  applyLink(second, other.toString());
  applyLink(first, mine.toString());
  return { states: [first, second], compare: other.has("mode") };
}

export function hashOf(states, compare) {
  const saved = new URLSearchParams(viewParams(states[0]));
  if (compare) {
    for (const [key, value] of Object.entries(viewParams(states[1], { look: false }))) saved.set(`b.${key}`, value);
  }
  return saved.toString().replaceAll("%3A", ":").replaceAll("%3B", ";");
}
