"""Construit les fichiers binaires du faux dossier en vrac (PDF et photos) à partir de eval/sources/.

Usage : python eval/build_corpus.py
Les textes sources restent la référence des passages attendus dans eval/questions.jsonl.
Une ligne <<PAGE>> dans une source PDF démarre une nouvelle page.
La sortie est déterministe (graine fixe, dates de création figées).
"""

import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SOURCES = HERE / "sources"
CORPUS = HERE / "corpus"
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
SEED = 2026


def build_pdf(source: Path, target: Path) -> None:
    from fpdf import FPDF

    pdf = FPDF(format="A4")
    pdf.set_creation_date(__import__("datetime").datetime(2026, 1, 1))
    pdf.add_font("DejaVu", "", FONT)
    pdf.set_font("DejaVu", size=11)
    pdf.set_auto_page_break(True, margin=18)
    pages = source.read_text(encoding="utf8").split("<<PAGE>>")
    for page in pages:
        pdf.add_page()
        for line in page.strip("\n").splitlines():
            if line.strip():
                pdf.multi_cell(0, 6, line, new_x="LMARGIN", new_y="NEXT")
            else:
                pdf.ln(4)
    pdf.output(str(target))


def build_image(source: Path, target: Path, rng: random.Random) -> None:
    from PIL import Image, ImageDraw, ImageFilter, ImageFont

    lines = source.read_text(encoding="utf8").strip("\n").splitlines()
    font = ImageFont.truetype(FONT, 30)
    width = max(int(font.getlength(l)) for l in lines) + 120
    height = 60 * len(lines) + 100
    # Papier légèrement gris, comme une photo prise au téléphone.
    image = Image.new("L", (width, height), 236)
    draw = ImageDraw.Draw(image)
    for i, line in enumerate(lines):
        draw.text((60 + rng.randint(-4, 4), 50 + 60 * i), line, font=font, fill=rng.randint(20, 45))
    image = image.rotate(rng.uniform(-1.2, 1.2), expand=True, fillcolor=210, resample=Image.BICUBIC)
    image = image.filter(ImageFilter.GaussianBlur(0.7))
    noise = Image.effect_noise(image.size, 10).point(lambda v: v - 128)
    image = Image.eval(Image.blend(image, noise.convert("L"), 0.0), lambda v: v)
    pixels = image.load()
    for _ in range(image.size[0] * image.size[1] // 60):
        x, y = rng.randrange(image.size[0]), rng.randrange(image.size[1])
        pixels[x, y] = max(0, min(255, pixels[x, y] + rng.randint(-40, 40)))
    image.convert("RGB").save(target, "PNG", optimize=True)


def main() -> int:
    rng = random.Random(SEED)
    count = 0
    for source in sorted((SOURCES / "pdf").glob("*.txt")):
        build_pdf(source, CORPUS / source.name[: -len(".txt")])
        count += 1
    for source in sorted((SOURCES / "img").glob("*.txt")):
        build_image(source, CORPUS / source.name[: -len(".txt")], rng)
        count += 1
    print(f"{count} fichiers construits dans {CORPUS.relative_to(HERE.parent)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
