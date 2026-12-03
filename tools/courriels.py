"""Courriels .eml : en-têtes, corps (texte ou HTML converti) et pièces jointes à importer à part.

Le cœur Rust découpe les boîtes .mbox en courriels avant de les confier ici ; chaque pièce jointe
revient sous forme d'octets pour devenir un dépôt distinct, rattaché à son courriel.
"""

import base64
import html
import re
from email import policy
from email.parser import BytesParser
from email.utils import parsedate_to_datetime
from html.parser import HTMLParser

# Les logos et pixels de suivi intégrés au HTML n'apportent rien à la recherche.
MIN_INLINE_IMAGE = 20 * 1024
MAX_ATTACHMENTS = 50
MAX_PASSAGE = 1500


class FormatError(ValueError):
    """Courriel illisible pour une raison durable."""


class _Text(HTMLParser):
    BLOCKS = {"p", "div", "br", "tr", "li", "h1", "h2", "h3", "h4", "h5", "h6", "table", "blockquote", "pre", "hr"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.parts, self.skip = [], 0

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style", "head", "title"):
            self.skip += 1
        elif tag in self.BLOCKS:
            self.parts.append("\n\n" if tag in ("p", "div", "table", "blockquote", "h1", "h2", "h3") else "\n")
        elif tag in ("td", "th"):
            self.parts.append(" | ")

    def handle_endtag(self, tag):
        if tag in ("script", "style", "head", "title"):
            self.skip = max(0, self.skip - 1)
        elif tag in self.BLOCKS:
            self.parts.append("\n")

    def handle_data(self, data):
        if not self.skip:
            self.parts.append(data)


def html_to_text(markup):
    parser = _Text()
    try:
        parser.feed(markup)
        parser.close()
    except Exception:  # HTML très abîmé : on garde le texte brut sans balises.
        return html.unescape(re.sub(r"<[^>]+>", " ", markup))
    text = "".join(parser.parts)
    lines = [re.sub(r"[ \t ]+", " ", line).strip(" |") for line in text.splitlines()]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()


def paragraphs(text):
    out = []
    for block in re.split(r"\r?\n\s*\r?\n", text):
        block = block.strip()
        while len(block) > MAX_PASSAGE:
            cut = block.rfind("\n", 0, MAX_PASSAGE)
            if cut < MAX_PASSAGE // 2:
                cut = block.rfind(" ", 0, MAX_PASSAGE)
            if cut < MAX_PASSAGE // 2:
                cut = MAX_PASSAGE
            out.append(block[:cut].strip())
            block = block[cut:].strip()
        if block:
            out.append(block)
    return out


def safe_name(name, fallback):
    name = re.sub(r'[\\/:*?"<>|\x00-\x1f]+', "_", (name or "").strip()).strip(". ")
    return name[:150] or fallback


def text_of(part):
    try:
        return part.get_content()
    except (LookupError, UnicodeError, AssertionError):
        payload = part.get_payload(decode=True) or b""
        return payload.decode("utf-8", errors="replace")


def mail_job(data):
    try:
        mail = BytesParser(policy=policy.default).parsebytes(data)
    except Exception as error:
        raise FormatError("Courriel illisible : " + str(error))
    if not any(mail[key] for key in ("From", "To", "Subject", "Date", "Message-ID")):
        raise FormatError("Ce fichier ne ressemble pas à un courriel (en-têtes absents).")

    headers = []
    for key, label in (("Date", "Date"), ("From", "De"), ("To", "À"), ("Cc", "Cc"), ("Subject", "Objet")):
        try:
            value = mail[key]
        except Exception:  # En-tête mal encodé : on garde la valeur brute.
            value = mail.get_all(key, [None])[0]
        if value:
            headers.append(f"{label} : {' '.join(str(value).split())}")

    body = mail.get_body(preferencelist=("plain", "html"))
    text = ""
    if body is not None:
        text = text_of(body)
        if body.get_content_type() == "text/html":
            text = html_to_text(text)

    attachments, names, skipped = [], [], 0
    seen = set()
    for index, part in enumerate(mail.iter_attachments()):
        content_type = part.get_content_type()
        filename = part.get_filename()
        if content_type == "message/rfc822":
            inner = part.get_payload()
            inner = inner[0] if isinstance(inner, list) and inner else inner
            payload = inner.as_bytes(policy=policy.default) if hasattr(inner, "as_bytes") else b""
            subject = inner.get("Subject", "") if hasattr(inner, "get") else ""
            filename = safe_name(filename or subject, f"courriel-joint-{index + 1}") + (
                "" if (filename or "").lower().endswith(".eml") else ".eml")
        else:
            payload = part.get_payload(decode=True) or b""
            if not filename:
                if content_type.startswith("image/") and len(payload) >= MIN_INLINE_IMAGE:
                    filename = f"image-{index + 1}.{content_type.split('/')[1].split('+')[0]}"
                else:
                    continue
            filename = safe_name(filename, f"piece-jointe-{index + 1}")
        if not payload:
            continue
        if part.get("Content-ID") and content_type.startswith("image/") and len(payload) < MIN_INLINE_IMAGE:
            continue
        names.append(filename)
        if filename in seen or len(attachments) >= MAX_ATTACHMENTS:
            skipped += 1
            continue
        seen.add(filename)
        attachments.append({"name": filename, "data": base64.b64encode(payload).decode()})

    passages = [{"text": "\n".join(headers)}] if headers else []
    passages += [{"text": p} for p in paragraphs(text)]
    if names:
        passages.append({"text": "Pièces jointes : " + ", ".join(names)})
    if len(passages) <= 1 and not attachments:
        raise FormatError("Ce courriel ne contient ni texte lisible ni pièce jointe.")

    created = None
    try:
        if mail["Date"]:
            created = int(parsedate_to_datetime(str(mail["Date"])).timestamp())
    except (TypeError, ValueError, IndexError, OverflowError):
        created = None
    subject = " ".join(str(mail["Subject"] or "").split()) if mail["Subject"] else ""
    result = {"passages": passages, "attachments": attachments, "created": created, "subject": subject}
    if skipped:
        result["warning"] = f"{skipped} pièce(s) jointe(s) en double ou au-delà de {MAX_ATTACHMENTS} non importée(s)."
    return result
