"""Exercise the shipped worker on local recordings without opening a vault."""

import base64
import io
import json
import random
import struct
import subprocess
import wave
from pathlib import Path

root = Path(__file__).resolve().parents[1]
resources = root / "src-tauri/resources"
exe = resources / "ka-worker/ka-worker.exe"


def recognize(data):
    req = dict(
        op="extract",
        kind="audio",
        data=base64.b64encode(data).decode(),
        resources=str(resources),
        models=str(root / "Livraison/Modeles"),
        speech=dict(model="parakeet"),
    )
    reply = json.loads(
        subprocess.run(
            [exe], input=json.dumps(req).encode(), capture_output=True, check=True
        ).stdout
    )
    assert "error" not in reply, reply
    return reply["value"]


def wave_bytes(frames):
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
        w.writeframes(frames)
    return buf.getvalue()


if __name__ == "__main__":
    rng = random.Random(1701)
    count = 16000 * 5
    cases = {
        "silence": bytes(count * 2),
        "bruit continu": struct.pack(
            "<" + "h" * count, *(rng.randint(-400, 400) for _ in range(count))
        ),
        "impulsion": bytes(16000)
        + struct.pack("<h", 24000)
        + bytes(2 * (count - 8001)),
    }
    for name, data in cases.items():
        assert recognize(wave_bytes(data)) == [], name
        print(name, "aucun passage", flush=True)
    sample = root / ".build/dictee/0.wav"
    if not sample.is_file():
        raise SystemExit("Créer la voix de test avec tools/bench_dictee.py --synth")
    passages = recognize(sample.read_bytes())
    assert passages and all(p["text"].strip() for p in passages), passages
    assert all(0 <= p["start"] < p["end"] for p in passages), passages
    print("parakeet", " ".join(p["text"] for p in passages), flush=True)

    # Two phrases straddling a pause longer than the Parakeet encoder window.
    with wave.open(str(sample)) as source:
        rate = source.getframerate()
        clip = source.readframes(source.getnframes())
        joined = io.BytesIO()
        with wave.open(joined, "wb") as target:
            target.setparams(source.getparams())
            target.writeframes(clip + bytes(35 * rate * source.getsampwidth() * source.getnchannels()) + clip)
    passages = recognize(joined.getvalue())
    assert len(passages) >= 2 and passages[-1]["start"] >= 35, passages
    assert all(first["end"] <= second["start"] for first, second in zip(passages, passages[1:])), passages
    print("Parakeet : horodatages vérifiés après 35 secondes de silence", flush=True)
