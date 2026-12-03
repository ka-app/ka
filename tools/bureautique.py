"""Documents de bureautique (.docx, .odt) : texte des paragraphes, titres et tableaux, dans l'ordre.

Lecture avec la bibliothèque standard seulement (zipfile + xml), sans réseau ni dépendance.
Un passage regroupe les paragraphes qui suivent un même titre, sans dépasser ~1 500 caractères,
et commence par le titre courant pour rester compréhensible seul.
"""

import io
import re
import zipfile
import xml.etree.ElementTree as ET

# Un document Word légitime dépasse rarement quelques Mo de XML : au-delà, c'est une archive piégée.
MAX_XML = 64 * 1024 * 1024
MAX_PASSAGE = 1500

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
OFFICE = "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}"
TEXT = "{urn:oasis:names:tc:opendocument:xmlns:text:1.0}"
TABLE = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}"


class FormatError(ValueError):
    """Fichier illisible pour une raison durable : inutile de réessayer."""


def read_xml(archive, name, required=True):
    try:
        info = archive.getinfo(name)
    except KeyError:
        if required:
            raise FormatError("Document incomplet : il manque " + name + ".")
        return None
    if info.file_size > MAX_XML:
        raise FormatError("Document trop volumineux une fois décompressé.")
    raw = archive.read(info)
    # Pas de DTD dans un document bureautique : on refuse les entités (expansion « billion laughs »).
    if b"<!DOCTYPE" in raw[:4096] or b"<!ENTITY" in raw:
        raise FormatError("Document refusé : déclarations XML inattendues.")
    try:
        return ET.fromstring(raw)
    except ET.ParseError as error:
        raise FormatError("Document abîmé : " + str(error))


def open_archive(data):
    try:
        archive = zipfile.ZipFile(io.BytesIO(data))
    except zipfile.BadZipFile:
        if data[:8] == b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1":
            raise FormatError("Document Word 97-2003 ou protégé par mot de passe : enregistre-le en .docx.")
        raise FormatError("Ce fichier n'est pas un document .docx ou .odt valide.")
    if "EncryptedPackage" in archive.namelist():
        raise FormatError("Document protégé par mot de passe : retire la protection puis réimporte-le.")
    return archive


def clean(text):
    return re.sub(r"[ \t ]+", " ", text).strip()


def group(blocks):
    """blocks : (niveau de titre ou 0, texte). Retourne des passages au format du worker."""
    passages, heading, current = [], "", []

    def flush():
        body = "\n".join(current).strip()
        if body:
            text = (heading + "\n" + body) if heading and not body.startswith(heading) else body
            passages.append({"text": text})
        current.clear()

    for level, text in blocks:
        text = text.strip()
        if not text:
            continue
        if level:
            flush()
            heading = text
            current.append(text)
            continue
        size = sum(len(x) + 1 for x in current)
        if current and size + len(text) > MAX_PASSAGE:
            flush()
        # Un paragraphe très long est coupé sur des fins de phrase.
        while len(text) > MAX_PASSAGE:
            cut = max(text.rfind(". ", 0, MAX_PASSAGE), text.rfind(" ", 0, MAX_PASSAGE))
            cut = cut + 1 if cut > MAX_PASSAGE // 2 else MAX_PASSAGE
            current.append(text[:cut].strip())
            flush()
            text = text[cut:].strip()
        if text:
            current.append(text)
    flush()
    return passages


# --- Word (.docx) -------------------------------------------------------------------------


def docx_text(node):
    parts = []
    for el in node.iter():
        tag = el.tag
        if tag == W + "t" and el.text:
            parts.append(el.text)
        elif tag == W + "tab":
            parts.append("\t")
        elif tag in (W + "br", W + "cr"):
            parts.append("\n")
        elif tag == W + "noBreakHyphen":
            parts.append("-")
    return clean("".join(parts).replace("\t", " "))


def docx_level(paragraph, styles):
    props = paragraph.find(W + "pPr")
    if props is None:
        return 0
    outline = props.find(W + "outlineLvl")
    if outline is not None:
        try:
            return int(outline.get(W + "val", "0")) + 1
        except ValueError:
            return 1
    style = props.find(W + "pStyle")
    if style is None:
        return 0
    name = styles.get(style.get(W + "val", ""), style.get(W + "val", "")).lower().replace(" ", "")
    found = re.match(r"(heading|titre|überschrift|titolo|título)(\d)", name)
    if found:
        return int(found.group(2))
    return 1 if name in ("title", "titre") else 0


def docx_blocks(body, styles):
    for child in body:
        if child.tag == W + "p":
            yield docx_level(child, styles), docx_text(child)
        elif child.tag == W + "tbl":
            for row in child.iter(W + "tr"):
                cells = [docx_text(cell) for cell in row.findall(W + "tc")]
                if any(cells):
                    yield 0, " | ".join(cells)
        elif child.tag == W + "sdt":
            content = child.find(W + "sdtContent")
            if content is not None:
                yield from docx_blocks(content, styles)


def docx_job(data):
    archive = open_archive(data)
    document = read_xml(archive, "word/document.xml")
    styles = {}
    style_root = read_xml(archive, "word/styles.xml", required=False)
    if style_root is not None:
        for style in style_root.iter(W + "style"):
            name = style.find(W + "name")
            if name is not None:
                styles[style.get(W + "styleId", "")] = name.get(W + "val", "")
    body = document.find(W + "body")
    if body is None:
        raise FormatError("Document Word sans contenu.")
    blocks = list(docx_blocks(body, styles))
    for part, label in (("word/footnotes.xml", "Notes de bas de page"), ("word/endnotes.xml", "Notes de fin")):
        root = read_xml(archive, part, required=False)
        if root is None:
            continue
        notes = [docx_text(note) for note in root if note.get(W + "type") in (None, "normal")]
        notes = [n for n in notes if n]
        if notes:
            blocks.append((1, label))
            blocks.extend((0, n) for n in notes)
    return group(blocks)


# --- OpenDocument (.odt) ------------------------------------------------------------------


def odt_text(node):
    parts = [node.text or ""]
    for child in node:
        if child.tag == TEXT + "s":
            parts.append(" " * int(child.get(TEXT + "c", "1") or 1))
        elif child.tag == TEXT + "tab":
            parts.append(" ")
        elif child.tag == TEXT + "line-break":
            parts.append("\n")
        elif child.tag == TEXT + "note":
            pass  # Les notes sont reprises à la fin.
        else:
            parts.append(odt_text(child))
        parts.append(child.tail or "")
    return "".join(parts)


def odt_blocks(node):
    for child in node:
        if child.tag == TEXT + "h":
            yield int(child.get(TEXT + "outline-level", "1") or 1), clean(odt_text(child))
        elif child.tag == TEXT + "p":
            yield 0, clean(odt_text(child))
        elif child.tag == TABLE + "table":
            for row in child.iter(TABLE + "table-row"):
                cells = [clean(" ".join(clean(odt_text(p)) for p in cell.iter(TEXT + "p")))
                         for cell in row.findall(TABLE + "table-cell")]
                if any(cells):
                    yield 0, " | ".join(cells)
        elif child.tag in (TEXT + "list", TEXT + "list-item", TEXT + "section", OFFICE + "text"):
            yield from odt_blocks(child)


def odt_job(data):
    archive = open_archive(data)
    root = read_xml(archive, "content.xml")
    body = root.find(OFFICE + "body")
    text = body.find(OFFICE + "text") if body is not None else None
    if text is None:
        raise FormatError("Ce fichier OpenDocument n'est pas un texte (.odt).")
    blocks = list(odt_blocks(text))
    notes = [clean(odt_text(n)) for n in text.iter(TEXT + "note-body")]
    if any(notes):
        blocks.append((1, "Notes"))
        blocks.extend((0, n) for n in notes if n)
    return group(blocks)


def office_job(data, name):
    lower = name.lower()
    if lower.endswith(".odt"):
        return odt_job(data)
    return docx_job(data)
