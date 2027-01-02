export function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

const minus = (text) => text.replace("-", "−");
export const fixed = (value, digits) => minus(value.toFixed(digits)).replace(/^−(0(?:\.0+)?)$/, "$1");
export const scientific = (value) => (value === 0 ? "0" : minus(value.toExponential(1)));

const RAISED = { "-": "⁻", 0: "⁰", 1: "¹", 2: "²", 3: "³", 4: "⁴", 5: "⁵", 6: "⁶", 7: "⁷", 8: "⁸", 9: "⁹" };

export function powerOfTen(value) {
  if (value === 0) return "0";
  let power = Math.floor(Math.log10(value) + 1e-9);
  let front = Number((value / 10 ** power).toPrecision(2));
  if (front === 10) [front, power] = [1, power + 1];
  const raised = [...String(power)].map((sign) => RAISED[sign]).join("");
  return `${front === 1 ? "" : `${front} × `}10${raised}`;
}

export function percent(value) {
  const size = Math.abs(100 * value);
  if (size !== 0 && size < 0.0095) return size < 1e-8 ? "0 %" : "< 0.01 %";
  return `${fixed(100 * value, size >= 10 ? 1 : 2)} %`;
}

export const short = (value) => Number(value.toPrecision(4)).toString();

export function facts(entries) {
  const list = element("dl", undefined, "facts");
  for (const [name, value, note] of entries) {
    const box = element("div");
    const detail = element("dd", value);
    if (note) detail.append(element("small", note));
    box.append(element("dt", name), detail);
    list.append(box);
  }
  return list;
}

export function maths(tex, display = false) {
  const node = element(display ? "div" : "span", undefined, display ? "formula" : "tex");
  window.katex.render(tex, node, { displayMode: display, throwOnError: false });
  return node;
}

export function rich(text, tag = "p", className) {
  const node = element(tag, undefined, className);
  text.split("$").forEach((part, index) => {
    if (part) node.append(index % 2 ? maths(part) : part);
  });
  return node;
}

export function button(label, action, className) {
  const made = element("button", label, className);
  made.type = "button";
  made.addEventListener("click", action);
  return made;
}
