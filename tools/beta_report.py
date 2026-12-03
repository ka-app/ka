"""Assemble les mesures de la CI de bêta (taille et mémoire) en un tableau Markdown."""

import json
import os
import pathlib
import sys

folder = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "report")


def load(name):
    path = folder / name
    return json.loads(path.read_text(encoding="utf-8-sig")) if path.exists() else None


def go(mib):
    return "—" if mib is None else (f"{mib / 1024:.2f} Go" if mib >= 1024 else f"{mib} Mo")


lines = ["## Bêta Ka · installeurs et mémoire", ""]
status = {"windows": os.environ.get("WINDOWS", "?"), "macos": os.environ.get("MACOS", "?")}
lines.append(f"Windows x64 : **{status['windows']}** · macOS Apple Silicon : **{status['macos']}**")
if os.environ.get("RUN_URL"):
    lines.append(f"Artefacts privés : {os.environ['RUN_URL']}")
lines += ["", "### Taille", "", "| | Installeur | Ressources embarquées | Détail |", "|---|---|---|---|"]
for label, key in (("Windows", "windows"), ("macOS", "macos")):
    size = load(f"{key}-size.json")
    if not size:
        lines.append(f"| {label} | — | — | |")
        continue
    parts = ", ".join(f"{p['name']} {go(p['mib'])}" for p in size.get("parts", []))
    signed = f" · signature : {size['signed']}" if "signed" in size else ""
    lines.append(f"| {label} | **{go(size['installerMib'])}**{signed} | {go(size['resourcesMib'])} | {parts} |")

lines += ["", "### Mémoire (pic mesuré sur le runner)", ""]
for label, key in (("Windows", "windows"), ("macOS", "macos")):
    ram = load(f"{key}-ram.json")
    if not ram:
        continue
    m = ram["machine"]
    lines += [f"**{label}** · {m['cpus']} processeurs, {go(m['ramMib'])} de mémoire", "",
              "| Processus | Pic RSS | Hausse mémoire système | Temps |", "|---|---|---|---|"]
    if "app" in ram:
        a = ram["app"]
        lines.append(f"| App au repos (fenêtre et WebView) | {go(a['idleRssMib'])} | {go(a['systemDeltaMib'])} | 25 s |")
    w = ram["worker"]
    secs = ", ".join(f"{k} {v} s" for k, v in w["seconds"].items())
    lines.append(f"| Worker ONNX (recherche, classement, vérification, entités) | {go(w['peakRssMib'])} | {go(w['systemDeltaMib'])} | {secs} |")
    for name, r in ram["llama"].items():
        lines.append(
            f"| llama-server {name} ({go(r['modelMib'])}, contexte 8 192) | {go(r['peakRssMib'])} | {go(r['systemDeltaMib'])} | "
            f"chargement {r['loadSeconds']} s, {r['promptTokens']} jetons lus à {r['promptPerSecond']}/s, {r['tokensPerSecond']} jetons/s écrits |"
        )
    for name, err in ram.get("errors", {}).items():
        lines += ["", f"<details><summary>Échec de la mesure {name}</summary>", "", "```", err.strip()[-1200:], "```", "</details>"]
    lines.append("")
lines.append("Sur Apple Silicon, la mémoire prise par Metal apparaît surtout dans la hausse de mémoire système, pas dans le RSS.")
print("\n".join(lines))
