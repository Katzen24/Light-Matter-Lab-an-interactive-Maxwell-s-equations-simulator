from __future__ import annotations

MIRROR = ";".join(["titania:61", "silica:108"] * 6)
FILTER = ";".join(["titania:61", "silica:108"] * 3 + ["titania:122"] + ["silica:108", "titania:61"] * 3)

EXAMPLES = [
    ("rainbow", "White light and prism", "A lens gathers a white beam and a prism opens its colours.", "mode=bench"),
    (
        "two-lenses",
        "Two lenses",
        "The second lens brings the focus closer.",
        "mode=bench&light=single&angle=0&pieces=convex:bk7:8:0:12:22:0;convex:bk7:15:0:12:22:0&beam=9",
    ),
    (
        "colour-error",
        "Colours out of focus",
        "One lens focuses blue closer than red.",
        "mode=bench&angle=0&pieces=convex:sf11:8:0:14:20:0&beam=11",
    ),
    (
        "beam-expander",
        "Beam expander",
        "A concave lens opens the beam and a convex one straightens it.",
        "mode=bench&light=single&angle=0&beam=3&pieces=concave:sf11:6:0:6:8:0;convex:bk7:20:0:15:16.6:0",
    ),
    (
        "point-lamp",
        "Lamp at a point",
        "A lens gathers what a small lamp spreads.",
        "mode=bench&light=single&angle=0&lamp=point&pieces=convex:sf11:11:0:16:13:0",
    ),
    (
        "both-ways",
        "Rays over waves",
        "The same lens with rays and with Maxwell's equations.",
        "mode=bench&light=single&angle=0&view=both&beam=9&show=intensity&pieces=convex:bk7:8:0:12:14:0",
    ),
    ("one-electron", "One electron", "A wave meets 1.2 nm of oxide and a trace gets through.", "mode=chip"),
    ("thin-oxide", "Oxide too thin", "At 0.6 nm the barrier hardly stops it.", "mode=chip&thickness=0.6"),
    (
        "over-the-top",
        "Enough energy",
        "Above the barrier it passes, and part still bounces.",
        "mode=chip&energy=4.2&scale=linear",
    ),
    (
        "chip-180",
        "Chip of 1999",
        "180 nm node, 2.0 nm of oxide. Leaks little.",
        "mode=chip&scene=leakage&thickness=2&voltage=1.6&gate=130",
    ),
    (
        "chip-90",
        "Chip of 2003",
        "90 nm node, 1.2 nm of oxide. Leaks a lot.",
        "mode=chip&scene=leakage&voltage=1.2",
    ),
    (
        "chip-45",
        "Chip of 2007",
        "45 nm node. A thicker insulator does the same work.",
        "mode=chip&scene=leakage&insulator=hfo2&thickness=5.13&voltage=1.1&gate=35",
    ),
    ("slits", "Two slits", "Two waves cross and draw bright and dark directions.", "mode=waves"),
    ("many-slits", "Five slits", "More slits make the bright directions narrower.", "mode=waves&count=5&spacing=1500"),
    ("grating", "Grating", "Grooves in glass split one beam into several.", "mode=waves&scene=grating"),
    ("lens", "Lens", "A lens a few waves wide gathers the light.", "mode=waves&scene=lens&show=intensity"),
    ("guide", "Light guide", "Light trapped in a strip half a micrometre wide.", "mode=waves&scene=guide"),
    ("rod", "Glass rod", "A thin glass rod focuses light just behind it.", "mode=waves&scene=cylinder"),
    (
        "gold-rod",
        "Gold rod",
        "Light shakes the electrons of a gold wire 200 nm thick.",
        "mode=waves&scene=cylinder&rod=gold&radius=100&polarisation=p&wavelength=560",
    ),
    ("pulse", "Pulse race", "A flash of 6 fs falls behind inside the glass.", "mode=waves&scene=pulse"),
    ("tunnel", "Across the gap", "Light crosses a gap that ray optics says it cannot.", "mode=tunnel"),
    ("wide-gap", "Gap too wide", "With 700 nm almost nothing gets through.", "mode=tunnel&gap=700"),
    ("closed", "Almost touching", "At 20 nm the gap hardly matters.", "mode=tunnel&gap=20"),
    ("hop", "Guide to guide", "Light leaks to the next guide and comes back.", "mode=tunnel&scene=guides"),
    ("glass", "Bare glass", "One part bends in, another bounces.", "mode=layers"),
    (
        "inside",
        "Trapped inside",
        "From glass to air at 50°, all of it returns.",
        "mode=layers&incident=bk7&exit=air&angle=50",
    ),
    (
        "coating",
        "Anti-glare",
        "A film of 115 nm, as on camera lenses.",
        "mode=layers&films=mgf2:115&angle=0&exit=sf11",
    ),
    ("mirror", "Glass mirror", "Twelve clear films reflect almost everything.", f"mode=layers&films={MIRROR}&angle=0"),
    ("filter", "Colour filter", "Two mirrors that let one colour through.", f"mode=layers&films={FILTER}&angle=0"),
    (
        "plasmon",
        "Gold and plasmon",
        "At one angle, 50 nm of gold stop reflecting.",
        "mode=layers&incident=bk7&films=gold:50&exit=air&angle=43.8&polarisation=p",
    ),
]


def example_list() -> list[dict]:
    return [{"key": key, "title": title, "note": note, "link": link} for key, title, note, link in EXAMPLES]
