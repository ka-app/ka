#!/usr/bin/env python3
"""Empreintes SHA-256 des installeurs de la bêta, et scan VirusTotal facultatif.

Usage : python3 tools/beta_checksums.py <dossier des artefacts> <dossier de sortie>

Écrit dans le dossier de sortie :
- SHA256SUMS.txt   : format `sha256sum`, à publier à côté des installeurs ;
- downloads.json   : lien, nom, taille, empreinte et lien VirusTotal de chaque installeur,
                     prêt à recopier dans beta.js de la landing (le lien vient de RELEASE_URL_BASE) ;
- resume.md        : tableau pour le résumé du run.

VirusTotal : seulement si la variable VT_API_KEY existe. Le fichier est alors envoyé
à VirusTotal (donc partagé avec ses partenaires antivirus). Le lien du rapport est
https://www.virustotal.com/gui/file/<sha256>. L'API publique gratuite suffit :
4 requêtes par minute, fichiers jusqu'à 650 Mo par l'URL d'envoi des gros fichiers.
"""
import hashlib
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request
import uuid

INSTALLEURS = {".exe": "windows-x64", ".dmg": "macos-arm64"}
VT = "https://www.virustotal.com/api/v3"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for bloc in iter(lambda: f.read(1 << 20), b""):
            h.update(bloc)
    return h.hexdigest()


def vt_requete(url, cle, data=None, headers=None, methode=None):
    req = urllib.request.Request(url, data=data, method=methode)
    req.add_header("x-apikey", cle)
    req.add_header("accept", "application/json")
    for k, v in (headers or {}).items():
        req.add_header(k, v)
    with urllib.request.urlopen(req, timeout=900) as r:
        return json.load(r)


def vt_connu(cle, empreinte):
    """Rapport existant pour cette empreinte, ou None."""
    try:
        return vt_requete(f"{VT}/files/{empreinte}", cle)
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise


def vt_envoyer(cle, path):
    """Envoie le fichier par l'URL des gros fichiers (> 32 Mo) et renvoie l'id d'analyse."""
    url = vt_requete(f"{VT}/files/upload_url", cle)["data"]
    borne = uuid.uuid4().hex
    tete = (
        f"--{borne}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{path.name}\"\r\n"
        "Content-Type: application/octet-stream\r\n\r\n"
    ).encode()
    corps = tete + path.read_bytes() + f"\r\n--{borne}--\r\n".encode()
    rep = vt_requete(url, cle, data=corps, headers={"Content-Type": f"multipart/form-data; boundary={borne}"}, methode="POST")
    return rep["data"]["id"]


def vt_attendre(cle, analyse, limite=1200):
    """Attend la fin de l'analyse (au plus `limite` secondes), en respectant 4 requêtes par minute."""
    debut = time.time()
    while time.time() - debut < limite:
        time.sleep(30)
        rep = vt_requete(f"{VT}/analyses/{analyse}", cle)["data"]["attributes"]
        if rep.get("status") == "completed":
            return rep.get("stats", {})
    return None


def detections(stats):
    if not stats:
        return None
    return {"malicious": stats.get("malicious", 0), "suspicious": stats.get("suspicious", 0),
            "total": sum(v for v in stats.values() if isinstance(v, int))}


def main():
    src, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    cle = os.environ.get("VT_API_KEY", "").strip()
    fichiers = sorted(p for p in src.rglob("*") if p.is_file() and p.suffix in INSTALLEURS)
    if not fichiers:
        sys.exit("Aucun installeur (.exe ou .dmg) trouvé dans " + str(src))

    lignes, entrees = [], []
    for p in fichiers:
        e = sha256(p)
        lignes.append(f"{e}  {p.name}")
        base = os.environ.get("RELEASE_URL_BASE", "").strip().rstrip("/")
        entree = {"platform": INSTALLEURS[p.suffix], "url": f"{base}/{p.name}" if base else "", "file": p.name, "bytes": p.stat().st_size,
                  "sha256": e, "virustotal": f"https://www.virustotal.com/gui/file/{e}", "scan": None}
        if cle:
            try:
                connu = vt_connu(cle, e)
                if connu:
                    entree["scan"] = detections(connu["data"]["attributes"].get("last_analysis_stats"))
                else:
                    entree["scan"] = detections(vt_attendre(cle, vt_envoyer(cle, p)))
            except Exception as err:  # le scan ne doit jamais faire échouer la bêta
                print(f"VirusTotal : échec pour {p.name} : {err}", file=sys.stderr)
                entree["virustotal"], entree["scan"] = None, "échec"
        else:
            entree["virustotal"] = None
        entrees.append(entree)

    (out / "SHA256SUMS.txt").write_text("\n".join(lignes) + "\n")
    (out / "downloads.json").write_text(json.dumps({"files": entrees}, indent=2, ensure_ascii=False) + "\n")

    md = ["## Empreintes des installeurs", "",
          "| Plateforme | Fichier | Taille | SHA-256 | VirusTotal |", "| --- | --- | --- | --- | --- |"]
    for x in entrees:
        if x["scan"] == "échec":
            vt = "échec de l'envoi (voir le journal)"
        elif not x["virustotal"]:
            vt = "non demandé"
        elif x["scan"] is None:
            vt = f"[rapport]({x['virustotal']}) (analyse en cours)"
        else:
            s = x["scan"]
            vt = f"[{s['malicious']} / {s['total']}]({x['virustotal']})"
            if s["suspicious"]:
                vt += f", {s['suspicious']} suspect(s)"
        md.append(f"| {x['platform']} | `{x['file']}` | {x['bytes'] / 1e6:.0f} Mo | `{x['sha256']}` | {vt} |")
    md += ["", "Quelques détections isolées sur un installeur neuf et non signé sont fréquentes "
           "(PyInstaller, NSIS)."]
    (out / "resume.md").write_text("\n".join(md) + "\n")
    print("\n".join(md))


if __name__ == "__main__":
    main()
