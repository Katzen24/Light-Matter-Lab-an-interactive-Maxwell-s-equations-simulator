from __future__ import annotations

import base64
import binascii
import io
import re
from datetime import date

from reportlab.lib import colors
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.lib.utils import ImageReader
from reportlab.platypus import Image, KeepTogether, Paragraph, SimpleDocTemplate, Spacer, Table, TableStyle

from web.params import BadParameter

WIDTH = A4[0] - 36 * mm
MOST_HEIGHT = 125 * mm
MOST_PIXELS = 9_000_000
MOST_SECTIONS = 14
MOST_ROWS = 60
MOST_CELLS = 6
MOST_TEXT = 1500
INK, SOFT, RULE = colors.HexColor("#1b2433"), colors.HexColor("#5c6980"), colors.HexColor("#cfd7e4")
BODY = ParagraphStyle("body", fontName="Helvetica", fontSize=9.5, leading=13.5, textColor=INK, spaceAfter=4)
SMALL = ParagraphStyle("small", parent=BODY, fontSize=8, leading=11, textColor=SOFT)
CELL = ParagraphStyle("cell", parent=BODY, fontSize=8.5, leading=11, spaceAfter=0)
TITLE = ParagraphStyle("title", parent=BODY, fontName="Helvetica-Bold", fontSize=19, leading=24)
HEAD = ParagraphStyle(
    "head", parent=BODY, fontName="Helvetica-Bold", fontSize=12, leading=16, spaceBefore=9, keepWithNext=1
)
WARNING = ParagraphStyle("warning", parent=BODY, backColor=colors.HexColor("#fff4dc"), borderPadding=6, spaceBefore=8)
RAISED = str.maketrans("⁰¹²³⁴⁵⁶⁷⁸⁹⁻", "0123456789-")
LOWERED = str.maketrans("₀₁₂₃₄₅₆₇₈₉", "0123456789")
PLAIN = str.maketrans({"−": "-", "λ": "lambda", "“": '"', "”": '"', "’": "'"})


def text(value: object) -> str:
    safe = str(value)[:MOST_TEXT].translate(PLAIN)
    safe = safe.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    safe = re.sub(r"[⁰¹²³⁴⁵⁶⁷⁸⁹⁻]+", lambda found: f"<super>{found[0].translate(RAISED)}</super>", safe)
    return re.sub(r"[₀-₉]+", lambda found: f"<sub>{found[0].translate(LOWERED)}</sub>", safe)


def listed(source: dict, name: str, most: int) -> list:
    found = source.get(name, [])
    if not isinstance(found, list) or len(found) > most:
        raise BadParameter(f"'{name}' has the wrong shape in the report")
    return found


def picture_of(raw: object) -> Image:
    try:
        data = base64.b64decode(str(raw).partition(",")[2], validate=True)
        reader = ImageReader(io.BytesIO(data))
        width, height = reader.getSize()
        known = reader._image.format in ("PNG", "JPEG")
    except (binascii.Error, OSError, ValueError, SyntaxError):
        raise BadParameter("the picture of the report cannot be read") from None
    if not known or width * height > MOST_PIXELS:
        raise BadParameter("the picture of the report is too large or not a PNG or JPEG")
    scale = min(WIDTH / width, MOST_HEIGHT / height)
    return Image(io.BytesIO(data), width * scale, height * scale)


def table_of(rows: list) -> Table:
    if not all(isinstance(row, list) and 1 <= len(row) <= MOST_CELLS for row in rows):
        raise BadParameter("'rows' has the wrong shape in the report")
    columns = max(map(len, rows))
    filled = [[Paragraph(text(cell), CELL) for cell in row + [""] * (columns - len(row))] for row in rows]
    first = 0.42 if columns > 1 else 1
    widths = [WIDTH * first] + [WIDTH * (1 - first) / max(1, columns - 1)] * (columns - 1)
    style = [("LINEBELOW", (0, 0), (-1, -1), 0.4, RULE), ("VALIGN", (0, 0), (-1, -1), "TOP")]
    return Table(filled, widths, style=TableStyle([*style, ("LEFTPADDING", (0, 0), (0, -1), 0)]))


def build_report(order: dict) -> bytes:
    story = [Paragraph(text(order.get("title", "Light Matter Lab")), TITLE)]
    story.append(Paragraph(f"Light Matter Lab, {date.today().isoformat()}", SMALL))
    story.append(Paragraph(text(order.get("warning", "")), WARNING))
    story += [Spacer(1, 8), picture_of(order.get("picture"))]
    for section in listed(order, "sections", MOST_SECTIONS):
        if not isinstance(section, dict):
            raise BadParameter("'sections' has the wrong shape in the report")
        block = [Paragraph(text(section.get("title", "")), HEAD)]
        block += [Paragraph(text(line), BODY) for line in listed(section, "text", MOST_ROWS)]
        rows = listed(section, "rows", MOST_ROWS)
        story += [KeepTogether([*block, table_of(rows)])] if rows else block
    page = io.BytesIO()
    margin = 18 * mm
    SimpleDocTemplate(
        page, pagesize=A4, leftMargin=margin, rightMargin=margin, topMargin=margin, bottomMargin=margin
    ).build(story)
    return page.getvalue()
