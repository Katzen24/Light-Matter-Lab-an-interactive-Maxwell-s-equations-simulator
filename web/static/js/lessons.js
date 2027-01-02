import { button, element, rich } from "./format.js";
import { t } from "./i18n.js";

export const LESSONS = [
  {
    title: "Light is a wave",
    link: "mode=waves",
    text: [
      "Light is a wave of electric and magnetic field. Here you see the field itself: blue where it points one way, amber where it points the other.",
      "Two narrow openings send out two round waves. Where they meet in step there is light. Where they meet out of step there is darkness.",
    ],
    tries: [
      ["Only one opening", "mode=waves&count=1"],
      ["Five openings", "mode=waves&count=5&spacing=1500"],
      ["The brightness instead of the wave", "mode=waves&show=intensity"],
    ],
  },
  {
    title: "Glass makes it turn",
    link: "mode=layers",
    text: [
      "Light is slower in glass, so its waves get closer together. When it enters at an angle, one side slows down first and the beam turns.",
      "Look at the ripples on the left: they are the incoming beam crossing the part that bounced.",
    ],
    tries: [
      ["Straight on", "mode=layers&angle=0"],
      ["Denser glass, sharper turn", "mode=layers&exit=sf11"],
      ["An angle with no reflection", "mode=layers&angle=56.6&polarisation=p"],
    ],
  },
  {
    title: "More than one lens",
    link: "mode=bench",
    text: [
      "A convex lens gathers the light and a concave one spreads it. Put one after another and each works on what the one before left.",
      "Glass bends blue more than red. A lens hides it, a prism shows it. Drag any piece and see where the light goes.",
    ],
    tries: [
      ["A beam made wider", "mode=bench&light=single&angle=0&beam=3&pieces=concave:sf11:6:0:6:8:0;convex:bk7:20:0:15:16.6:0"],
      ["Blue and red do not focus together", "mode=bench&angle=0&beam=11&pieces=convex:sf11:8:0:14:20:0"],
      ["The same bench with waves", "mode=bench&view=waves"],
    ],
  },
  {
    title: "Total reflection",
    link: "mode=layers&incident=bk7&exit=air&angle=50",
    text: [
      "Now the light goes from glass to air. Beyond a certain angle, about 41° for this glass, no ray can come out, and everything returns.",
      "But look closely at the surface. The wave does enter the air. It fades within a fraction of a micrometre and carries no light away.",
    ],
    tries: [
      ["Below the limit, at 38°", "mode=layers&incident=bk7&exit=air&angle=38"],
      ["The fading wave, seen by brightness", "mode=layers&incident=bk7&exit=air&angle=50&show=decibels"],
    ],
  },
  {
    title: "Through the forbidden gap",
    link: "mode=tunnel",
    text: [
      "Bring a second glass close to the first. It catches the fading wave before it dies, and light appears where rays say there should be none.",
      "This is tunnelling. The light that crosses drops exponentially with the gap: widen it and see.",
    ],
    tries: [
      ["Almost touching, 20 nm", "mode=tunnel&gap=20"],
      ["A wide gap, 700 nm", "mode=tunnel&gap=700"],
      ["Both side by side", "mode=tunnel&gap=50&b.mode=tunnel&b.gap=400"],
      ["From one light guide to another", "mode=tunnel&scene=guides"],
    ],
  },
  {
    title: "The leak inside a chip",
    link: "mode=chip",
    text: [
      "An electron is a wave too, so the same thing happens to it. In a transistor the wall is a layer of oxide a few atoms thick, and part of the wave comes out on the other side.",
      "One crossing is rare, but millions of electrons try all the time. Every 0.2 nm less makes the leak ten times larger, and that is why chips changed the material in 2007.",
    ],
    tries: [
      ["The leak of a whole transistor", "mode=chip&scene=leakage"],
      ["Hardly any oxide, 0.6 nm", "mode=chip&thickness=0.6"],
      ["The answer of 2007: hafnium", "mode=chip&scene=leakage&insulator=hfo2&thickness=5.13&voltage=1.1&gate=35"],
      ["Chips of 1999 and 2003, side by side", "mode=chip&scene=leakage&thickness=2&voltage=1.6&gate=130&b.mode=chip&b.scene=leakage&b.voltage=1.2"],
    ],
  },
  {
    title: "Thin films decide",
    link: "mode=layers&films=mgf2:115&angle=0&exit=sf11",
    text: [
      "A film a quarter of a wave thick returns two small waves that cancel. The glass almost stops reflecting. Camera lenses have films like this one.",
      "Stack many films and the opposite happens: all the small waves return in step and clear materials become a mirror.",
    ],
    tries: [
      ["The same glass without the film", "mode=layers&angle=0&exit=sf11"],
      ["A mirror of twelve clear films", "mode=layers&angle=0&films=titania:61;silica:108;titania:61;silica:108;titania:61;silica:108;titania:61;silica:108;titania:61;silica:108;titania:61;silica:108"],
    ],
  },
  {
    title: "Metal answers back",
    link: "mode=layers&incident=bk7&films=gold:50&exit=air&angle=43.8&polarisation=p",
    text: [
      "In gold there are electrons free to move. At one angle the light drives them into a wave that runs along the surface, and the reflection drops.",
      "The plot by angle shows how narrow that dip is. A few molecules stuck to the gold are enough to shift it, and medical sensors measure that shift.",
    ],
    tries: [
      ["The other polarisation: nothing happens", "mode=layers&incident=bk7&films=gold:50&exit=air&angle=43.8"],
      ["A gold wire", "mode=waves&scene=cylinder&rod=gold&radius=100&polarisation=p&wavelength=560"],
    ],
  },
];

export class Lessons {
  constructor(host, { open, close }) {
    Object.assign(this, { host, open, close, step: 0 });
  }

  start(step = 0) {
    this.step = step;
    this.show();
    this.open(LESSONS[step].link);
  }

  show() {
    const { title, text, tries } = LESSONS[this.step];
    const dots = element("div", undefined, "steps");
    dots.append(
      ...LESSONS.map((lesson, index) => {
        const dot = button(`${index + 1}`, () => this.start(index));
        dot.setAttribute("aria-label", t("Step {n}: {title}", { n: index + 1, title: t(lesson.title) }));
        dot.setAttribute("aria-current", index === this.step ? "step" : "false");
        return dot;
      }),
    );
    const experiments = element("div", undefined, "tries");
    experiments.append(element("h3", t("Try it")), ...tries.map(([label, link]) => button(t(label), () => this.open(link))));
    const last = this.step === LESSONS.length - 1;
    const moves = element("div", undefined, "moves");
    const back = button(t("Back"), () => this.start(this.step - 1));
    back.disabled = this.step === 0;
    moves.append(back, last ? button(t("Finish"), this.close, "primary") : button(t("Next"), () => this.start(this.step + 1), "primary"));
    this.host.replaceChildren(dots, element("h2", t(title)), ...text.map((part) => rich(t(part))), experiments, moves);
  }
}
