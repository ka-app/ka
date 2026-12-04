"""One offline inference job per process. JSON input/output, no HTTP client."""

import os

os.environ.update(
    HF_HUB_OFFLINE="1",
    TRANSFORMERS_OFFLINE="1",
    HF_HUB_DISABLE_TELEMETRY="1",
    TOKENIZERS_PARALLELISM="false",
)
import base64
import io
import json
import sys
import re
from contextlib import closing
from pathlib import Path


from functools import lru_cache


@lru_cache(maxsize=1)
def pp_reader():
    import rapidocr
    from rapidocr import ModelType, OCRVersion, RapidOCR

    # RapidOCR télécharge un modèle absent : on exige ceux livrés avec l'app, Ka reste hors ligne.
    models = Path(rapidocr.__file__).parent / "models"
    needed = ["PP-OCRv6_det_small.onnx", "PP-OCRv6_rec_small.onnx", "ch_ppocr_mobile_v2.0_cls_mobile.onnx"]
    if not all((models / name).is_file() for name in needed):
        raise FileNotFoundError("Modèles PP-OCR absents")
    # Le classifieur à 180° brouillait des lignes droites pendant les mesures.
    options = {"Global.use_cls": False, "Global.log_level": "error"}
    for part in ("Det", "Rec"):
        options[part + ".ocr_version"] = OCRVersion.PPOCRV6
        options[part + ".model_type"] = ModelType.SMALL
    return RapidOCR(params=options)


def group_lines(lines, page):
    """lines : (x, y, largeur, hauteur, texte, score) en fractions de l'image."""
    rows = []
    for line in sorted(lines, key=lambda l: l[1] + l[3] / 2):
        middle = line[1] + line[3] / 2
        if rows and middle < rows[-1]["bottom"] - line[3] * 0.25:
            rows[-1]["cells"].append(line)
            rows[-1]["bottom"] = max(rows[-1]["bottom"], line[1] + line[3])
        else:
            rows.append({"cells": [line], "top": line[1], "bottom": line[1] + line[3]})
    passages, bottom = [], None
    for row in rows:
        cells = sorted(row["cells"])
        height = max(c[3] for c in cells)
        if bottom is None or row["top"] - bottom > height * 0.9 or len(passages[-1]["text"]) > 900:
            passages.append(dict(text="", rects=[], page=page, uncertain=False))
        current = passages[-1]
        for x, y, w, h, text, score in cells:
            prefix = " " if current["text"] else ""
            start = len((current["text"] + prefix).encode("utf-16-le")) // 2
            current["text"] += prefix + text
            current["rects"].append([x, y, w, h, start, start + len(text.encode("utf-16-le")) // 2])
            # shortcut: seuil d'incertitude non calibré, à régler sur de vraies photos annotées.
            current["uncertain"] |= score < 0.8
        bottom = row["bottom"]
    return passages


def image_ocr(image, resources, page=1):
    try:
        import numpy as np

        rgb = image.convert("RGB")
        width, height = rgb.size
        found = pp_reader()(np.asarray(rgb))
        lines = []
        for box, text, score in zip(found.boxes if found.boxes is not None else [], found.txts or [], found.scores or []):
            xs, ys = [float(p[0]) for p in box], [float(p[1]) for p in box]
            if text.strip():
                lines.append((max(0, min(xs)) / width, max(0, min(ys)) / height,
                              (max(xs) - min(xs)) / width, (max(ys) - min(ys)) / height,
                              text.strip(), float(score)))
        return group_lines(lines, page)
    except (ImportError, FileNotFoundError) as error:
        print(f"PP-OCR indisponible, lecture avec Tesseract : {error}", file=sys.stderr)
        return tesseract_ocr(image, resources, page)


def tesseract_ocr(image, resources, page=1):
    import tesserocr

    w, h = image.size
    with tesserocr.PyTessBaseAPI(
        path=str(resources / "tessdata"), lang="fra+eng"
    ) as api:
        api.SetImage(image.convert("RGB"))
        rows = api.GetTSVText(0).splitlines()
    groups = {}
    for row in rows:
        fields = row.split("\t", 11)
        if len(fields) != 12 or fields[0] != "5" or not fields[11].strip():
            continue
        key = tuple(fields[1:4])
        words, boxes, confidence = groups.setdefault(key, ([], [], []))
        x, y, ww, hh = map(int, fields[6:10])
        start = boxes[-1][5] + 1 if boxes else 0
        words.append(fields[11])
        end = start + len(fields[11].encode("utf-16-le")) // 2
        boxes.append([x / w, y / h, ww / w, hh / h, start, end])
        confidence.append(float(fields[10]))
    return [
        dict(text=" ".join(words), rects=boxes, page=page, uncertain=min(conf) < 60)
        for words, boxes, conf in groups.values()
    ]


def progress():
    if "--serve" in sys.argv:
        sys.stdout.buffer.write(b'{"progress":true}\n')
        sys.stdout.buffer.flush()


class Unreadable(ValueError):
    """Le fichier ne pourra pas être lu en réessayant : le cœur ne le remet pas en file."""


# Une page dont la couche texte compte moins de caractères visibles est relue en OCR si elle porte une image
# (scan avec un simple tampon ou numéro de page dans la couche texte).
SCAN_TEXT_MIN = 25


def open_pdf(data):
    import pypdfium2 as pdfium

    try:
        return pdfium.PdfDocument(data)
    except pdfium.PdfiumError as error:
        message = str(error).lower()
        if "password" in message:
            raise Unreadable("PDF protégé par mot de passe : retire la protection puis réimporte-le.")
        raise Unreadable("PDF abîmé ou incomplet : " + str(error))


def has_image(page):
    import pypdfium2.raw as pdfium_c

    try:
        return any(True for _ in page.get_objects(filter=[pdfium_c.FPDF_PAGEOBJ_IMAGE], max_depth=2))
    except Exception:
        return True


def pdf_job(req, data, resources):
    try:
        return pdf_pages(req, data, resources)
    except MemoryError:
        raise Unreadable("PDF trop lourd pour la mémoire disponible.")


def pdf_pages(req, data, resources):
    with open_pdf(data) as doc:
        if req["op"] == "render":
            with closing(doc[req["page"] - 1]) as page:
                w, h = page.get_size()
                bitmap = page.render(scale=min(2, 1600 / max(w, h)))
                buf = io.BytesIO()
                bitmap.to_pil().convert("RGB").save(buf, format="JPEG", quality=86)
                return {
                    "image": base64.b64encode(buf.getvalue()).decode(),
                    "pages": len(doc),
                }
        out, failed = [], []
        for i in range(len(doc)):
            if i:
                progress()  # Un long scan dépasse sinon le délai d'attente du cœur entre deux messages.
            try:
                out.extend(pdf_page(doc, i, resources))
            except MemoryError:
                raise
            except Exception as error:  # Une page abîmée ne doit pas faire perdre les autres.
                print(f"Page {i + 1} illisible : {error}", file=sys.stderr)
                failed.append(i + 1)
        if failed and len(failed) == len(doc):
            raise Unreadable("Aucune page de ce PDF n'a pu être lue.")
        if failed:
            pages = ", ".join(map(str, failed[:12])) + (" …" if len(failed) > 12 else "")
            return {"passages": out, "warning": f"Pages non lues : {pages}."}
        return out


def pdf_page(doc, i, resources):
    out = []
    with closing(doc[i]) as page, closing(page.get_textpage()) as layer:
        count = layer.count_chars()
        visible = len("".join(layer.get_text_range().split())) if count else 0
        if not count or visible == 0 or (visible < SCAN_TEXT_MIN and has_image(page)):
            w, h = page.get_size()
            try:
                read = image_ocr(page.render(scale=min(3, 2700 / max(w, h))).to_pil(), resources, i + 1)
            except Exception:
                if not visible:
                    raise
                read = []  # L'OCR a échoué : on garde au moins les quelques mots de la couche texte.
            if read or not visible:
                return read
        w, h = page.get_size()
        pos = 0
        while pos < count:
            n = min(900, count - pos)
            if pos + n < count:
                while (
                    n > 700
                    and not layer.get_text_range(pos + n - 1, 1).isspace()
                ):
                    n -= 1
            raw_text = layer.get_text_range(pos, n)
            text = raw_text.strip()
            left_trim = len(raw_text) - len(raw_text.lstrip())
            # PDFium can omit glyphs or insert breaks in the returned string.
            # Only attach offsets when each word maps back to its PDF range.
            ranges = []
            aligned = len(raw_text) == n and all(ord(char) <= 0xffff for char in raw_text)
            if aligned:
                for word in re.finditer(r"\S+", text):
                    begin = pos + left_trim + word.start()
                    if layer.get_text_range(begin, len(word[0])) != word[0]:
                        ranges.clear()
                        break
                    ranges.append((begin, len(word[0]), [word.start(), word.end()]))
            rects = []
            for begin, length, offsets in ranges or [(pos, n, [])]:
                for j in range(layer.count_rects(begin, length)):
                    left, bottom, right, top = layer.get_rect(j)
                    rects.append([left / w, 1 - top / h, (right - left) / w,
                                  (top - bottom) / h, *offsets])
            if text:
                out.append(dict(text=text, page=i + 1, rects=rects))
            pos += n
    return out


def complete_person_spans(text, spans):
    """Join adjacent name parts without crossing punctuation or coordination."""
    result = []
    for span in spans:
        start, end = span["begin"], span["end"]
        if span["label"] == "PER":
            while start and text[start-1].isalpha():
                start -= 1
            while end < len(text) and text[end].isalpha():
                end += 1
            if result and result[-1]["label"] == "PER":
                prev = result[-1]
                gap = text[prev["end"]:start]
                left = text[prev["begin"]:prev["end"]]
                right = text[start:end]
                if start < prev["end"] or (
                    gap and all(c in " \t\u00a0" for c in gap)
                    and len(left.split()) == 1 and len(right.split()) == 1
                    and left[:1].isupper() and right[:1].isupper()
                ):
                    prev["end"] = max(end, prev["end"])
                    continue
        result.append(dict(label=span["label"],begin=start,end=end))
    return result


@lru_cache(maxsize=4)
def onnx_model(pack):
    import onnxruntime as ort
    from tokenizers import Tokenizer

    tokenizer = Tokenizer.from_file(str(pack / "tokenizer.json"))
    tokenizer.enable_truncation(max_length=512)
    pad = tokenizer.token_to_id("<pad>")
    tokenizer.enable_padding(pad_id=pad if pad is not None else 0)
    options = ort.SessionOptions()
    options.intra_op_num_threads = min(6, os.cpu_count() or 2)
    options.inter_op_num_threads = 1
    session = ort.InferenceSession(
        str(pack / "onnx/model_quantized.onnx"),
        sess_options=options,
        providers=["CPUExecutionProvider"],
    )
    return session, tokenizer


def inference(req, pack):
    import numpy as np
    session, tokenizer = onnx_model(pack)
    op = req["op"]
    texts = req["texts"]
    labels = (
        json.loads((pack / "config.json").read_text(encoding="utf8")).get(
            "id2label", {}
        )
        if (pack / "config.json").exists()
        else {}
    )
    # Lots de textes de longueur voisine : le remplissage jusqu'au plus long du lot coûte moins cher.
    # L'ordre d'origine est rétabli à la fin. La reconnaissance d'entités garde l'ordre (sortie par texte).
    order = list(range(len(texts)))
    if op in ("rank", "verify", "search"):
        size = (lambda i: len(str(texts[i]))) if op != "verify" else (lambda i: len(texts[i][0]) + len(texts[i][1]))
        order.sort(key=size)
    texts = [texts[i] for i in order]
    results = []
    for offset in range(0, len(texts), 4):
        group = texts[offset : offset + 4]
        if op == "rank":
            batch = [(req["question"], x) for x in group]
        elif op == "verify":
            batch = [tuple(pair) for pair in group]
        elif op == "search" and req.get("query"):
            batch = [
                "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: "
                + x
                for x in group
            ]
        else:
            batch = group
        enc = tokenizer.encode_batch(batch)
        ids = np.array([e.ids for e in enc], dtype=np.int64)
        mask = np.array([e.attention_mask for e in enc], dtype=np.int64)
        fields = {
            "input_ids": ids,
            "attention_mask": mask,
            "token_type_ids": np.array([e.type_ids for e in enc], dtype=np.int64),
            "position_ids": np.maximum(np.cumsum(mask, axis=1) - 1, 0),
        }
        outputs = session.run(
            None, {i.name: fields[i.name] for i in session.get_inputs()}
        )
        z = outputs[0]
        if op == "search":
            if z.ndim == 3:
                z = z[np.arange(len(group)), mask.sum(axis=1) - 1]
            z = z / np.maximum(np.linalg.norm(z, axis=1, keepdims=True), 1e-10)
            results.extend(z.tolist())
        elif op == "rank":
            results.extend((1 / (1 + np.exp(-np.clip(z.flatten(), -40, 40)))).tolist())
        elif op == "verify":
            chance = np.exp(z - z.max(axis=1, keepdims=True))
            chance /= chance.sum(axis=1, keepdims=True)
            idx = next(int(k) for k, v in labels.items() if v.lower() == "entailment")
            results.extend(chance[:, idx].tolist())
        else:
            for text, e, logits in zip(group, enc, z):
                entities = []
                current = None
                for (a, b), scores in zip(e.offsets, logits):
                    if b <= a:
                        continue
                    ix = int(scores.argmax())
                    tag = labels.get(str(ix), "O")
                    probs = np.exp(scores - scores.max())
                    conf = probs[ix] / probs.sum()
                    if tag == "O" or conf < 0.8:
                        current = None
                        continue
                    typ = tag.split("-")[-1]
                    if typ not in ("PER", "LOC", "ORG"):
                        current = None
                        continue
                    if (
                        tag.startswith("B-")
                        or current is None
                        or current["label"] != typ
                    ):
                        current = {"label": typ, "begin": a, "end": b}
                        entities.append(current)
                    else:
                        current["end"] = b
                results.append(
                    [
                        {"label": e["label"], "name": text[e["begin"] : e["end"]]}
                        for e in complete_person_spans(text, entities)
                    ]
                )
    restored = [None] * len(results)
    for position, value in zip(order, results):
        restored[position] = value
    return restored


def parakeet_passages(audio, regions, folder):
    import transcribe_cpp

    # Use original sample positions for citations and cap each encoder input.
    spans = []
    for region in regions:
        start, end = region["start"], region["end"]
        if spans and end - spans[-1][0] <= 28 * 16000:
            spans[-1][1] = end
        else:
            spans.append([start, end])

    passages = []
    with transcribe_cpp.Model(str(folder / "parakeet-ultra-Q8_0.gguf"), backend="cpu") as model:
        with model.session(n_threads=min(6, os.cpu_count() or 2)) as session:
            for start, end in spans:
                result = session.run(audio[start:end], timestamps="segment")
                for segment in result.segments:
                    if segment.text.strip():
                        passages.append(dict(text=segment.text.strip(),
                            start=start / 16000 + segment.t0_ms / 1000,
                            end=min(end / 16000, start / 16000 + segment.t1_ms / 1000)))
    return passages


@lru_cache(maxsize=1)
def _espeak_lib():
    import ctypes
    import espeakng_loader

    lib = espeakng_loader.load_library()
    if lib is None:
        raise RuntimeError("Bibliothèque espeak-ng introuvable.")
    lib.espeak_Initialize.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_char_p, ctypes.c_int]
    lib.espeak_Initialize.restype = ctypes.c_int
    lib.espeak_SetVoiceByName.argtypes = [ctypes.c_char_p]
    lib.espeak_SetVoiceByName.restype = ctypes.c_int
    lib.espeak_TextToPhonemes.argtypes = [ctypes.POINTER(ctypes.c_void_p), ctypes.c_int, ctypes.c_int]
    lib.espeak_TextToPhonemes.restype = ctypes.c_char_p
    data_parent = str(Path(espeakng_loader.get_data_path()).parent)
    if lib.espeak_Initialize(2, 0, data_parent.encode("utf-8"), 0x8000) < 0:
        raise RuntimeError("Impossible d'initialiser espeak-ng.")
    return lib


def _clean_for_speech(text):
    text = re.sub(r"\[\s*P?\s*\d+(?:\s*[,;]\s*P?\s*\d+)*\s*\]", "", text)
    text = re.sub(r"https?://\S+", "", text)
    text = re.sub(r"[`*_#]+", " ", text)
    text = re.sub(r"^\s*[-•·]\s+", "", text, flags=re.MULTILINE)
    text = re.sub(r"\s+", " ", text).strip()
    return text


def _espeak_voice(lang):
    code = (lang or "fr").lower().replace("_", "-")
    if code.startswith("fr"):
        return "fr"
    if code in ("en-us", "en"):
        return "en-us"
    if code in ("en-gb", "en-uk"):
        return "en"
    if code.startswith("es"):
        return "es"
    if code.startswith("it"):
        return "it"
    return "fr"


def _phonemize_clause(lib, text):
    import ctypes

    if not text.strip():
        return ""
    buf = ctypes.create_string_buffer(text.encode("utf-8"))
    ptr = ctypes.c_void_p(ctypes.addressof(buf))
    parts = []
    while ptr.value:
        chunk = lib.espeak_TextToPhonemes(ctypes.byref(ptr), 1, 2)
        if not chunk:
            break
        parts.append(chunk.decode("utf-8", errors="ignore").strip())
    return " ".join(p for p in parts if p)


def _normalize_ipa(phonemes):
    import unicodedata

    # NFD décompose les voyelles nasales françaises (ex. ɔ̃ -> ɔ + \u0303) présentes dans le vocabulaire Kokoro.
    s = unicodedata.normalize("NFD", phonemes)
    for src, dst in (
        ("tʃ", "\u02a7"),
        ("dʒ", "\u02a4"),
        ("ts", "\u02a6"),
        ("dz", "\u02a3"),
        ("g", "\u0261"),
    ):
        s = s.replace(src, dst)
    return s


def _text_to_phonemes(text, lang):
    lib = _espeak_lib()
    voice_name = _espeak_voice(lang)
    if lib.espeak_SetVoiceByName(voice_name.encode("utf-8")) != 0:
        lib.espeak_SetVoiceByName(b"fr")
    parts = re.split(r"([,;:.!?—…]+)", text)
    out = []
    for part in parts:
        if not part:
            continue
        if re.fullmatch(r"[,;:.!?—…]+", part):
            out.append(part[0] + " ")
        else:
            ph = _phonemize_clause(lib, part)
            if ph:
                out.append(_normalize_ipa(ph))
    return re.sub(r"\s+", " ", "".join(out)).strip()


@lru_cache(maxsize=1)
def _kokoro_model(pack):
    import onnxruntime as ort

    vocab = json.loads((pack / "tokenizer.json").read_text(encoding="utf-8"))["model"]["vocab"]
    options = ort.SessionOptions()
    options.intra_op_num_threads = min(6, os.cpu_count() or 2)
    options.inter_op_num_threads = 1
    session = ort.InferenceSession(
        str(pack / "onnx/model_quantized.onnx"),
        sess_options=options,
        providers=["CPUExecutionProvider"],
    )
    return session, vocab


def _split_sentences(text, max_chars=240):
    raw = [s.strip() for s in re.split(r"(?<=[.!?…])\s+|\n+", text) if s.strip()]
    chunks = []
    for sent in raw:
        if len(sent) <= max_chars:
            chunks.append(sent)
        else:
            buf = ""
            for clause in re.split(r"(?<=[,;:])\s+", sent):
                if buf and len(buf) + 1 + len(clause) > max_chars:
                    chunks.append(buf)
                    buf = clause
                else:
                    buf = f"{buf} {clause}".strip()
            if buf:
                chunks.append(buf)
    return chunks


def kokoro_speak(req, pack):
    import wave
    import numpy as np

    clean = _clean_for_speech(req.get("text", ""))
    if not clean:
        return {"audio": "", "sampleRate": 24000, "duration": 0.0}
    voice = str(req.get("voice") or "ff_siwis")
    if not re.fullmatch(r"[a-z]{2}_[a-z0-9]+", voice):
        voice = "ff_siwis"
    voice_path = pack / "voices" / f"{voice}.bin"
    if not voice_path.is_file():
        voice_path = pack / "voices" / "ff_siwis.bin"
    if not voice_path.is_file():
        raise FileNotFoundError("Voix Kokoro introuvable.")

    lang = str(req.get("lang") or "fr")
    speed = float(req.get("speed") or 1.0)
    speed = max(0.6, min(1.6, speed))

    session, vocab = _kokoro_model(pack)
    voice_data = np.fromfile(str(voice_path), dtype=np.float32).reshape(-1, 1, 256)
    id_name = session.get_inputs()[0].name
    speed_arr = np.array([speed], dtype=np.float32)
    pause = np.zeros(int(24000 * 0.16), dtype=np.float32)

    segments = []
    for sentence in _split_sentences(clean):
        phonemes = _text_to_phonemes(sentence, lang)
        ids = [vocab[ch] for ch in phonemes if ch in vocab]
        if not ids:
            continue
        for start in range(0, len(ids), 380):
            piece = ids[start : start + 380]
            if not piece:
                continue
            style_idx = min(len(piece), voice_data.shape[0] - 1)
            style = voice_data[style_idx]
            input_ids = np.array([[0, *piece, 0]], dtype=np.int64)
            audio = session.run(
                None,
                {id_name: input_ids, "style": style, "speed": speed_arr},
            )[0].reshape(-1).astype(np.float32)
            if audio.size:
                segments.append(audio)
                segments.append(pause)
            progress()

    if not segments:
        return {"audio": "", "sampleRate": 24000, "duration": 0.0}
    if len(segments) > 1:
        segments.pop()
    waveform = np.concatenate(segments)
    peak = float(np.max(np.abs(waveform)))
    if peak > 0.98:
        waveform = waveform * (0.95 / peak)
    pcm = np.clip(waveform * 32767.0, -32768, 32767).astype(np.int16)

    buf = io.BytesIO()
    with wave.open(buf, "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(24000)
        wav.writeframes(pcm.tobytes())
    return {
        "audio": base64.b64encode(buf.getvalue()).decode("ascii"),
        "sampleRate": 24000,
        "duration": round(len(pcm) / 24000.0, 2),
    }


def run(req):
    op = req["op"]
    resources = Path(req["resources"])
    models = Path(req["models"])
    if op in ("search", "rank", "verify", "entities"):
        return inference(req, models / op)
    if op == "speak":
        return kokoro_speak(req, models / "kokoro")
    data = base64.b64decode(req["data"])
    if req["kind"] == "tableau":
        from tables import csv_job, xlsx_job

        name = req.get("name", "")
        return xlsx_job(data) if name.lower().endswith((".xlsx", ".xlsm")) else csv_job(data, name)
    if req["kind"] == "courriel":
        from courriels import mail_job

        return mail_job(data)
    if req["kind"] == "document":
        from bureautique import office_job

        return office_job(data, req.get("name", ""))
    if op == "render" or req["kind"] == "pdf":
        return pdf_job(req, data, resources)
    if req["kind"] == "image":
        from PIL import Image, ImageOps

        try:
            im = Image.open(io.BytesIO(data))
            im.load()
        except (Image.UnidentifiedImageError, Image.DecompressionBombError, OSError, SyntaxError) as error:
            raise Unreadable("Image illisible ou abîmée : " + str(error))
        with im:
            image = ImageOps.exif_transpose(im)
            # Au-delà, l'OCR ralentit sans lire mieux ; les zones restent en fractions de l'image.
            if max(image.size) > 5000:
                image.thumbnail((5000, 5000))
            return image_ocr(image, resources)
    import numpy as np
    import av
    from itertools import chain

    preferences = req.get("speech", {})
    model = None
    results = []
    offset = 0
    fifo = av.AudioFifo()
    resampler = av.AudioResampler(format="s16", layout="mono", rate=16000)
    with av.open(io.BytesIO(data), metadata_errors="ignore") as container:
        for frame in chain(container.decode(audio=0), [None]):
            for converted in resampler.resample(frame):
                converted.pts = None
                fifo.write(converted)
            while fifo.samples >= 16000*120 or (frame is None and fifo.samples):
                count = min(fifo.samples, 16000*120)
                audio = fifo.read(count).to_ndarray().reshape(-1).astype(np.float32) / 32768
                chunks, model = transcribe_block(audio, models, preferences, model)
                for chunk in chunks:
                    results.append({**chunk, "start":chunk["start"]+offset/16000,
                                    "end":chunk["end"]+offset/16000})
                offset += count
                progress()
    return results


def transcribe_block(audio, models, preferences, model):
    import numpy as np
    from faster_whisper import WhisperModel
    from faster_whisper.vad import get_speech_timestamps, VadOptions
    from faster_whisper.transcribe import restore_speech_timestamps
    if audio.size == 0 or np.max(np.abs(audio)) < 0.0001:
        return [], model
    parakeet = preferences.get("model") == "parakeet"
    regions = get_speech_timestamps(audio, VadOptions(
        min_speech_duration_ms=150, min_silence_duration_ms=550, speech_pad_ms=250,
        max_speech_duration_s=27 if parakeet else float("inf"),
    ))
    if not regions:
        return [], model
    if parakeet:
        return parakeet_passages(audio, regions, models / "parakeet"), model
    speech = np.concatenate([audio[r["start"]:r["end"]] for r in regions])

    model = model or WhisperModel(
        str(models / "voice_hq"),
        device="cpu",
        compute_type="int8",
        local_files_only=True,
        cpu_threads=min(6, os.cpu_count() or 2),
    )
    language = preferences.get("language", "auto")
    segments, _ = model.transcribe(
        speech, condition_on_previous_text=False, beam_size=5,
        language=None if language=="auto" else language,
        hotwords=preferences.get("words") or None,
    )
    return [
        dict(text=s.text.strip(), start=s.start, end=s.end)
        for s in restore_speech_timestamps(segments, regions, 16000)
        if s.text.strip()
    ], model


def permanent(error):
    """Erreur liée au fichier lui-même : réessayer ne changera rien."""
    names = {kind.__name__ for kind in type(error).__mro__}
    return bool(names & {"Unreadable", "FormatError", "UnidentifiedImageError", "PdfiumError", "InvalidDataError"})


def reply(raw):
    try:
        result = {"value": run(json.loads(raw))}
    except Exception as error:
        result = {"error": str(error) or type(error).__name__}
        if permanent(error):
            result["permanent"] = True
    return json.dumps(result, ensure_ascii=False, allow_nan=False).encode("utf-8")


if __name__ == "__main__":
    if "--serve" in sys.argv:
        for line in sys.stdin.buffer:
            sys.stdout.buffer.write(reply(line) + b"\n")
            sys.stdout.buffer.flush()
            del line
    else:
        sys.stdout.buffer.write(reply(sys.stdin.buffer.read()))
