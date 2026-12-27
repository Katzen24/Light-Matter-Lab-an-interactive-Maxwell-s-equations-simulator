from __future__ import annotations

MIRROR = ";".join(["titania:61", "silica:108"] * 6)
FILTER = ";".join(["titania:61", "silica:108"] * 3 + ["titania:122"] + ["silica:108", "titania:61"] * 3)

EXAMPLES = [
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
