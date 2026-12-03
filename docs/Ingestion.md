# Ingestion des fichiers

> Code : `src-tauri/src/ingest.rs` (file, import, dossier surveillé), `tools/worker.py`, `tools/courriels.py`, `tools/bureautique.py`.
> Tests : `cargo test --manifest-path src-tauri/Cargo.toml ingest` et `python -m pytest tools/test_ingest.py`.

Tout reste sur la machine. Le lecteur Python est lancé hors ligne (`HF_HUB_OFFLINE`, modèles OCR livrés avec l’app) et les tests Python échouent si une connexion réseau est tentée.

## Formats

| Format | Lecture | Citation |
| --- | --- | --- |
| `.txt`, `.md`, `.markdown` | Rust, immédiate. UTF-8, UTF-16 avec BOM, sinon Windows-1252 (anciens fichiers Windows). Un fichier binaire renommé est refusé. | paragraphe |
| `.docx`, `.odt` (genre « Document ») | Python, bibliothèque standard. Titres, paragraphes, tableaux (`cellule \| cellule`) et notes, dans l’ordre. Un passage commence par son titre. Les fichiers Word 97, protégés ou piégés (entités XML, archive démesurée) sont refusés avec un message clair. | passage |
| `.pdf` | PDFium. Une page sans couche texte, ou avec moins de 25 caractères visibles et une image (scan avec tampon), passe en OCR. Une page abîmée n’arrête pas les autres : « Pages non lues : 3, 7. » PDF protégé ou abîmé : échec définitif. | page + zones surlignées |
| Images | OCR PP-OCRv6, sinon Tesseract fra+eng. Orientation EXIF corrigée, images géantes réduites à 5 000 px. | zones surlignées |
| Vocaux (`.wav`, `.m4a`, `.mp3`, `.flac`, `.ogg`, `.opus`, `.webm`, `.aac`, `.mp4`) | Silero VAD + Parakeet Ultra, horodatage par segment. | seconde |
| `.eml` | En-têtes (Date, De, À, Cc, Objet), corps texte ou HTML converti (sans scripts ni styles, tableaux conservés). Le titre devient l’objet, la date celle du courriel. **Chaque pièce jointe lisible devient un dépôt à part**, dans le même Espace, rattaché au courriel (`ingest_parts`). Un courriel joint (`message/rfc822`) est lu comme un `.eml`. Logos intégrés ignorés. | passage |
| `.mbox` | Découpée en courriels par le cœur Rust (mboxo/mboxrd, Gmail, Thunderbird) ; chaque courriel suit le chemin `.eml`. | passage |
| `.csv`, `.tsv`, `.xlsx` | inchangé (`tools/tables.py`). | ligne |

## Dédoublonnage

1. **Mêmes octets** : empreinte SHA-256, du même côté de l’isolement (inchangé).
2. **Même courriel** : même `Message-ID`, même côté de l’isolement (`mail_ids`). Un courriel présent en `.eml` puis dans une `.mbox` n’est importé qu’une fois.
3. **Même texte** : après lecture, l’empreinte du texte normalisé est comparée (`text_hashes`). Un PDF réenregistré avec d’autres métadonnées est signalé « Même texte que « … » » sans être supprimé.

## File d’attente et reprise

- La file vit dans la base : un dépôt `pending` reprend après un redémarrage ou un verrouillage.
- **Le coffre est relâché pendant la lecture** (OCR, transcription) : l’interface reste utilisable. Au retour, le résultat n’est rangé que si le même coffre est ouvert et le dépôt toujours en attente (supprimé entre-temps : abandonné sans erreur).
- Une seule lecture à la fois. Les essais ratés passent après les nouveaux dépôts.
- Panne passagère (lecteur arrêté, délai dépassé) : nouvel essai après 30 s, puis 2 min ; au troisième échec, le dépôt passe « À reprendre ».
- Fichier en cause (abîmé, protégé, vide, pas un courriel) : échec immédiat avec le message du lecteur, sans nouvel essai.
- Un long PDF signale sa progression page par page pour ne pas dépasser le délai d’attente du lecteur.
- **Réglages → Coffre → File d’import** montre l’état et permet de reprendre tous les échecs d’un coup.

## Dossier surveillé

- Passage toutes les 30 s quand le coffre est ouvert ; fichiers inchangés ignorés (taille + date, table `watch_files` ; l’ancien cache `meta` est repris).
- Fichiers ignorés : cachés, verrous Office (`~$…`, `.~lock.…`), téléchargements en cours (`.part`, `.crdownload`, `.tmp`…). Un fichier modifié il y a moins de 5 s attend le passage suivant.
- 100 fichiers lus au plus par passage ; le lot suivant est lu aussitôt après.
- **Nouvelle version d’un fichier** : elle remplace l’ancienne dans l’Espace où l’utilisateur l’avait rangée. Si l’ancienne porte un travail (citation dans un carnet, transcription corrigée, annotation, fait tranché), elle est gardée et marquée « Une version plus récente de ce fichier a été importée ».
- Un dépôt supprimé dans Ka ne revient pas tant que le fichier ne change pas. Un fichier supprimé du dossier reste dans le coffre.
