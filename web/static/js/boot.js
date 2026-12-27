import { boot, t } from "./i18n.js";

export { boot };
export const { choices, defaults, palettes, ranges, mostFilms } = boot;
export const materials = new Map(boot.materials.map((entry) => [entry.key, { ...entry, name: t(entry.name) }]));
export const examples = boot.examples.map((entry) => ({ ...entry, title: t(entry.title), note: t(entry.note) }));
export const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
