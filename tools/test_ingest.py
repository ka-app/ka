"""Lecteurs de l'ingestion, sans modèle d'IA : python -m pytest tools/test_ingest.py

Les documents sont fabriqués dans le test. L'OCR utilise Tesseract français/anglais s'il est installé
(COFFRE_TESSDATA ou emplacements Linux habituels) ; sinon ces cas sont sautés.
"""

import base64
import io
import json
import os
import socket
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).parent))
import worker  # noqa: E402
from bureautique import FormatError, docx_job, odt_job  # noqa: E402
from courriels import html_to_text, mail_job  # noqa: E402


@pytest.fixture(autouse=True)
def no_network(monkeypatch):
    """L'ingestion doit rester locale : toute connexion fait échouer le test."""

    def refuse(*args, **kwargs):
        raise AssertionError("Connexion réseau interdite pendant l'ingestion")

    monkeypatch.setattr(socket.socket, "connect", refuse)
    monkeypatch.setattr(socket, "create_connection", refuse)


def tessdata():
    candidates = [os.environ.get("COFFRE_TESSDATA", "")]
    candidates += [f"/usr/share/tesseract-ocr/{v}/tessdata" for v in ("5", "4.00")]
    for folder in candidates:
        if folder and (Path(folder) / "fra.traineddata").is_file():
            return Path(folder)
    return None


@pytest.fixture
def resources(tmp_path):
    folder = tessdata()
    if folder is None:
        pytest.skip("Tesseract fra absent")
    try:
        import tesserocr  # noqa: F401
    except ImportError:
        pytest.skip("tesserocr absent")
    (tmp_path / "tessdata").symlink_to(folder)
    return tmp_path


def call(kind, data, name="fichier", resources="/nonexistent", **extra):
    request = {"op": "extract", "kind": kind, "name": name, "data": base64.b64encode(data).decode(),
               "resources": str(resources), "models": "/nonexistent", **extra}
    return json.loads(worker.reply(json.dumps(request).encode()))


# --- Word / OpenDocument -------------------------------------------------------------------

DOCX_DOC = """<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:r><w:t>Contrat Atlas</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Le délai de paiement est de </w:t></w:r><w:r><w:t>trente jours.</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Poste</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Montant</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>Audit</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>800 €</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:pPr><w:pStyle w:val="Titre2"/></w:pPr><w:r><w:t>Résiliation</w:t></w:r></w:p>
<w:p><w:r><w:t>Préavis de deux mois.</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>
</w:body></w:document>"""
DOCX_STYLES = """<?xml version="1.0" encoding="UTF-8"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:style w:styleId="Titre1"><w:name w:val="heading 1"/></w:style>
<w:style w:styleId="Titre2"><w:name w:val="heading 2"/></w:style></w:styles>"""
DOCX_NOTES = """<?xml version="1.0" encoding="UTF-8"?>
<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:t>---</w:t></w:r></w:p></w:footnote>
<w:footnote w:id="1"><w:p><w:r><w:t>Selon l'avenant du 3 mars.</w:t></w:r></w:p></w:footnote></w:footnotes>"""


def make_zip(files):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, content in files.items():
            z.writestr(name, content)
    return buf.getvalue()


def docx(document=DOCX_DOC):
    return make_zip({"[Content_Types].xml": "<Types/>", "word/document.xml": document,
                     "word/styles.xml": DOCX_STYLES, "word/footnotes.xml": DOCX_NOTES})


def test_docx_keeps_order_headings_tables_and_notes():
    passages = docx_job(docx())
    texts = [p["text"] for p in passages]
    assert texts[0].startswith("Contrat Atlas\n")
    assert "Le délai de paiement est de trente jours." in texts[0]
    assert "Audit | 800 €" in texts[0]
    assert texts[1].startswith("Résiliation") and "Préavis de deux mois." in texts[1]
    assert "---" not in "".join(texts)
    assert texts[-1] == "Notes de bas de page\nSelon l'avenant du 3 mars."


def test_long_docx_section_is_split_and_keeps_its_heading():
    paragraphs = "".join(f"<w:p><w:r><w:t>Phrase numéro {i} du rapport annuel détaillé.</w:t></w:r></w:p>" for i in range(200))
    document = DOCX_DOC.replace("<w:tbl>", paragraphs + "<w:tbl>")
    passages = docx_job(docx(document))
    assert len(passages) > 4
    assert all(len(p["text"]) <= 1600 for p in passages)
    assert all(p["text"].startswith("Contrat Atlas") for p in passages[:4])


def test_docx_through_worker_protocol():
    reply = call("document", docx(), "contrat.docx")
    assert "value" in reply
    assert any("trente jours" in p["text"] for p in reply["value"])


def test_broken_or_legacy_office_files_are_permanent_errors():
    for data in (b"pas un zip", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + b"\0" * 64, make_zip({"autre.xml": "<a/>"})):
        reply = call("document", data, "rapport.docx")
        assert reply.get("permanent") is True, reply
    legacy = call("document", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + b"\0" * 64, "x.docx")
    assert ".docx" in legacy["error"]


def test_xml_entities_are_refused():
    bomb = '<?xml version="1.0"?><!DOCTYPE w [<!ENTITY a "aaaaaaaaaa">]><w:document xmlns:w="x">&a;</w:document>'
    with pytest.raises(FormatError):
        docx_job(docx(bomb))


def test_odt_headings_paragraphs_tables():
    content = """<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
 xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0">
<office:body><office:text>
<text:h text:outline-level="1">Compte rendu</text:h>
<text:p>Réunion<text:s/>du lundi avec <text:span>Claire</text:span>.<text:note><text:note-body><text:p>Note jointe.</text:p></text:note-body></text:note></text:p>
<text:list><text:list-item><text:p>Valider le budget</text:p></text:list-item></text:list>
<table:table><table:table-row><table:table-cell><text:p>Lot</text:p></table:table-cell><table:table-cell><text:p>3</text:p></table:table-cell></table:table-row></table:table>
</office:text></office:body></office:document-content>"""
    passages = odt_job(make_zip({"mimetype": "application/vnd.oasis.opendocument.text", "content.xml": content}))
    text = "\n".join(p["text"] for p in passages)
    assert "Compte rendu" in text and "Réunion du lundi avec Claire." in text
    assert "Valider le budget" in text and "Lot | 3" in text
    assert "Notes\nNote jointe." in text


# --- Courriels -----------------------------------------------------------------------------


def build_mail():
    from email.message import EmailMessage

    inner = EmailMessage()
    inner["Subject"] = "Devis initial"
    inner["From"] = "fournisseur@example.org"
    inner.set_content("Le devis initial était de 600 euros.")

    mail = EmailMessage()
    mail["Subject"] = "=?utf-8?q?R=C3=A9union_budg=C3=A9taire?="
    mail["From"] = "Claire Martin <claire@example.org>"
    mail["To"] = "moi@example.org"
    mail["Date"] = "Tue, 01 Dec 2026 10:30:00 +0100"
    mail["Message-ID"] = "<abc@example.org>"
    mail.set_content("<html><head><style>p{color:red}</style></head><body><p>Bonjour,</p>"
                     "<p>Le budget validé est de <b>12 000 €</b>.</p><table><tr><td>Lot</td><td>2</td></tr></table>"
                     "<script>alert(1)</script></body></html>", subtype="html")
    mail.add_attachment(docx(), maintype="application",
                        subtype="vnd.openxmlformats-officedocument.wordprocessingml.document", filename="contrat.docx")
    mail.add_attachment(b"\x89PNG" + b"0" * 100, maintype="image", subtype="png")  # logo sans nom : ignoré
    mail.add_attachment(inner)
    return mail.as_bytes()


def test_html_mail_with_attachments():
    result = mail_job(build_mail())
    texts = [p["text"] for p in result["passages"]]
    assert texts[0].splitlines()[0].startswith("Date : ")
    assert "Objet : Réunion budgétaire" in texts[0]
    assert "De : Claire Martin <claire@example.org>" in texts[0]
    body = "\n".join(texts)
    assert "Le budget validé est de 12 000 €." in body
    assert "alert" not in body and "color:red" not in body
    assert "Lot | 2" in body
    names = [a["name"] for a in result["attachments"]]
    assert names == ["contrat.docx", "Devis initial.eml"]
    assert texts[-1] == "Pièces jointes : contrat.docx, Devis initial.eml"
    assert base64.b64decode(result["attachments"][0]["data"]) == docx()
    assert b"600 euros" in base64.b64decode(result["attachments"][1]["data"])
    assert result["created"] == 1796117400  # 1er décembre 2026, 9 h 30 UTC


def test_plain_mail_still_works_and_non_mail_is_refused():
    plain = b"From: a@b.fr\r\nSubject: Rappel\r\n\r\nLa cle est chez le voisin.\r\n\r\nA demain."
    result = mail_job(plain)
    assert [p["text"] for p in result["passages"]][1:] == ["La cle est chez le voisin.", "A demain."]
    reply = call("courriel", b"juste du texte sans en-tete\n\nrien", "x.eml")
    assert reply.get("permanent") is True


def test_html_to_text_handles_broken_markup():
    assert html_to_text("<p>Un <b>deux") == "Un deux"
    assert "trois" in html_to_text("<div>trois<br>quatre</div>")


# --- PDF et images -------------------------------------------------------------------------


def text_pdf(pages):
    """PDF minimal avec une couche texte Helvetica, une page par entrée."""
    objects = ["<< /Type /Catalog /Pages 2 0 R >>", None, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    kids = []
    for text in pages:
        stream = f"BT /F1 14 Tf 72 720 Td ({text}) Tj ET".encode("latin-1")
        objects.append(f"<< /Length {len(stream)} >>\nstream\n{stream.decode('latin-1')}\nendstream")
        content = len(objects)
        objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {content} 0 R "
                       "/Resources << /Font << /F1 3 0 R >> >> >>")
        kids.append(f"{len(objects)} 0 R")
    objects[1] = f"<< /Type /Pages /Kids [{' '.join(kids)}] /Count {len(kids)} >>"
    out = bytearray(b"%PDF-1.4\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n{body}\nendobj\n".encode("latin-1")
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF".encode()
    return bytes(out)


def picture(text, size=(1400, 500)):
    from PIL import Image, ImageDraw, ImageFont

    image = Image.new("RGB", size, "white")
    font = ImageFont.load_default(size=56)
    ImageDraw.Draw(image).text((60, 200), text, fill="black", font=font)
    return image


def test_pdf_text_layer_keeps_pages():
    reply = call("pdf", text_pdf(["Facture Atlas 2026 montant total 800 euros", "Seconde page du contrat signe"]))
    passages = reply["value"]
    assert [p["page"] for p in passages] == [1, 2]
    assert "800 euros" in passages[0]["text"] and passages[0]["rects"]


def test_damaged_pdf_is_permanent():
    reply = call("pdf", b"%PDF-1.4\nrien de lisible")
    assert reply.get("permanent") is True
    assert "PDF" in reply["error"]


def test_scanned_pdf_is_read_by_ocr(resources):
    buf = io.BytesIO()
    picture("Rapport annuel Atlas").save(buf, format="PDF", resolution=150)
    reply = call("pdf", buf.getvalue(), resources=resources)
    text = " ".join(p["text"] for p in reply["value"])
    assert "Atlas" in text
    assert all(p["page"] == 1 for p in reply["value"])


def test_image_ocr_and_corrupt_image(resources):
    buf = io.BytesIO()
    picture("Quittance de loyer").save(buf, format="PNG")
    reply = call("image", buf.getvalue(), resources=resources)
    text = " ".join(p["text"] for p in reply["value"])
    assert "Quittance" in text and reply["value"][0]["rects"]
    broken = call("image", b"\x89PNG\r\n\x1a\ncasse", resources=resources)
    assert broken.get("permanent") is True


def test_transient_errors_are_not_marked_permanent():
    reply = call("audio-inconnu", b"x", "x.bin")
    assert "error" in reply and not reply.get("permanent")
