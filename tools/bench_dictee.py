"""Compare two local models on the same offline French synthetic recordings (Windows)."""

import json, re, sys, time, unicodedata
from pathlib import Path

root = Path(__file__).resolve().parents[1]
folder = root / ".build/dictee"
cases = [
    (
        "La carte du projet Atlas utilise MapLibre pour afficher les pistes cyclables.",
        "Map Libre",
    ),
    ("Demain matin, Léa présente la nouvelle carte à la mairie.", ""),
    ("La version de MapLibre sera testée jeudi à quatorze heures.", "Map Libre"),
    ("Le contrat prévoit un délai de trente jours après la signature.", ""),
    (
        "Nous utilisons PostgreSQL et MapLibre pour le projet de cartographie.",
        "Map Libre",
    ),
    ("Le client demande une copie du devis avant vendredi.", ""),
]


def tokens(s):
    s = unicodedata.normalize("NFKD", s.casefold())
    return re.findall(
        r"[a-z0-9]+", "".join(c for c in s if not unicodedata.combining(c))
    )


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev = row
        row = [i]
        for j, y in enumerate(b, 1):
            row.append(min(prev[j] + 1, row[-1] + 1, prev[j - 1] + int(x != y)))
    return row[-1]


def synth():
    import win32com.client

    folder.mkdir(parents=True, exist_ok=True)
    speaker = win32com.client.Dispatch("SAPI.SpVoice")
    voices = [
        v
        for v in speaker.GetVoices()
        if any(
            s in v.GetDescription().lower() for s in ("hortense", "french", "français")
        )
        or "40c" in v.GetAttribute("Language").lower()
    ]
    if not voices:
        raise RuntimeError("Voix française locale requise.")
    speaker.Voice = voices[0]
    print("Voix :", voices[0].GetDescription(), flush=True)
    for i, (reference, spoken) in enumerate(cases):
        stream = win32com.client.Dispatch("SAPI.SpFileStream")
        stream.Open(str(folder / f"{i}.wav"), 3, False)
        speaker.AudioOutputStream = stream
        speaker.Speak(reference.replace("MapLibre", spoken))
        stream.Close()


def compare():
    from faster_whisper import WhisperModel

    results = {}
    for pack, settings in [
        ("voice", dict(beam_size=3)),
        ("voice_hq", dict(beam_size=5, language="fr")),
        (
            "voice_hq_lexique",
            dict(beam_size=5, language="fr", hotwords="MapLibre, PostgreSQL"),
        ),
    ]:
        model = WhisperModel(
            str(root / "Livraison/Modeles" / pack.replace("_lexique", "")),
            device="cpu",
            compute_type="int8",
            local_files_only=True,
            cpu_threads=6,
        )
        rows = []
        for i, (ref, _) in enumerate(cases):
            start = time.perf_counter()
            segments, _ = model.transcribe(str(folder / f"{i}.wav"), **settings)
            got = " ".join(s.text.strip() for s in segments).strip()
            rows.append(
                dict(
                    reference=ref,
                    texte=got,
                    erreurs=distance(tokens(ref), tokens(got)),
                    mots=len(tokens(ref)),
                    secondes=round(time.perf_counter() - start, 2),
                )
            )
        results[pack] = rows
        print(pack, rows, flush=True)
        del model
    (folder / "resultats.json").write_text(
        json.dumps(results, ensure_ascii=False, indent=2), encoding="utf8"
    )


def compare_medium(path):
    from faster_whisper import WhisperModel
    from faster_whisper.audio import decode_audio
    from faster_whisper.vad import get_speech_timestamps, VadOptions
    import numpy as np

    samples = []
    for i, (reference, _) in enumerate(cases):
        audio = decode_audio(str(folder / f"{i}.wav"))
        spans = get_speech_timestamps(
            audio,
            VadOptions(
                min_speech_duration_ms=150,
                min_silence_duration_ms=550,
                speech_pad_ms=250,
            ),
        )
        samples.append(
            (reference, np.concatenate([audio[r["start"] : r["end"]] for r in spans]))
        )
    results = {}
    for name, source in [
        ("Small", root / "Livraison/Modeles/voice_hq"),
        ("Medium", path),
    ]:
        model = WhisperModel(
            str(source),
            device="cpu",
            compute_type="int8",
            cpu_threads=6,
            local_files_only=True,
        )
        rows = []
        for reference, audio in samples:
            start = time.perf_counter()
            segments, _ = model.transcribe(
                audio,
                language="fr",
                hotwords="MapLibre, PostgreSQL",
                beam_size=5,
                condition_on_previous_text=False,
            )
            text = " ".join(s.text.strip() for s in segments)
            rows.append(
                dict(
                    reference=reference,
                    texte=text,
                    errors=distance(tokens(reference), tokens(text)),
                    seconds=round(time.perf_counter() - start, 2),
                )
            )
        results[name] = rows
        print(
            name,
            sum(r["errors"] for r in rows),
            sum(r["seconds"] for r in rows),
            flush=True,
        )
        del model
    (folder / "medium-012.json").write_text(
        json.dumps(results, ensure_ascii=False, indent=2), encoding="utf8"
    )


if __name__ == "__main__":
    if "--synth" in sys.argv:
        synth()
    elif "--compare-medium" in sys.argv:
        compare_medium(Path(sys.argv[sys.argv.index("--compare-medium") + 1]))
    else:
        compare()
