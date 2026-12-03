# Banc d'évaluation des réponses

Mesure ce que Ka répond sur un faux dossier personnel « en vrac », avec le vrai pipeline de l'application.

## Contenu

| Chemin | Rôle |
|---|---|
| `corpus/` | Le dossier en vrac importé tel quel : 53 fichiers (notes, transcriptions de vocaux, PDF, photos à lire par OCR, courriels `.eml`, tableaux CSV), en français et en anglais. Une même personne fictive, Camille Morel : travaux de la maison, santé (elle, sa fille Inès, sa mère), papiers, travail (projet Orion, client Brekker), voyages (Lisbonne, Japon), divers. |
| `sources/` | Le texte d'origine des PDF et des photos. `build_corpus.py` en tire les fichiers binaires de `corpus/`. |
| `questions.jsonl` | 186 questions : 137 avec réponse attendue, 25 sans réponse (refus attendu), 24 pièges. 162 en français, 24 en anglais (dont des questions croisées : question anglaise sur un document français et l'inverse). |
| `make_questions.py` | Génère `questions.jsonl` (plus lisible à maintenir que le JSONL). |
| `run_eval.py` | Lance le pipeline et note les réponses. |
| `../src-tauri/src/eval_bench.rs` | Test Rust ignoré appelé par `run_eval.py`. Il crée un coffre jetable, importe `corpus/` avec `Vault::import_in`, extrait avec le worker, indexe avec `retrieval::enrich`, puis pose chaque question avec `retrieval::ask_with_sources`, la fonction derrière l'action « ask » de l'interface. |
| `results/<label>/` | `raw.jsonl` (réponses brutes), `details.jsonl` (verdict par question), `summary.json`, `report.md`. |

## Format d'une question

```json
{"id": "q001", "kind": "answer", "lang": "fr", "domain": "travaux",
 "question": "Quel est le montant TTC du devis révisé du plombier pour la salle de bain ?",
 "sources": [{"file": "Re_ devis salle de bain.eml", "passage": "Nouveau total : 7 980,00 € TTC"}],
 "values": ["7 980|7980"]}
```

- `kind` : `answer`, `refusal` (l'information n'existe pas dans le dossier) ou `trap`. Un piège précise `expect` (`answer` ou `refuse`) et parfois `forbidden`, les valeurs qu'il ne faut pas donner (valeur obsolète, autre personne, injection).
- `passage` est une sous-chaîne exacte du fichier (ou de sa source dans `sources/`). `run_eval.py --check` le vérifie.
- `values` : chaque valeur doit figurer dans la réponse ; `|` sépare des variantes acceptées.

## Lancer

```bash
python3 eval/run_eval.py --check                                  # questions et passages valides ?
python3 eval/run_eval.py --label base --writer writer             # tout le banc (environ 45 min sur 4 cœurs)
python3 eval/run_eval.py --label essai --only q001,q004,q172      # quelques questions
python3 eval/run_eval.py --label apres --baseline base            # rapport avec écarts par rapport à « base »
python3 eval/run_eval.py --label base --score-only                # renoter sans relancer
```

Options : `--locale fr|en` (langue de l'interface simulée, donc celle dans laquelle l'IA rédige ; défaut : français, comme la base), `--writer gemma|writer|writer_large` (profil de rédaction, défaut : celui d'un nouveau coffre), `--models` (défaut `.build/models`), `--import-models <dossier Modeles>` (vérifie les empreintes et pose les marqueurs, comme « Installer depuis un dossier local »), `--device cpu`.

Sous Windows, les ressources du build habituel suffisent (`ka-worker.exe`, `llama-server.exe`). Sous Linux, `bash eval/setup_linux.sh` prépare le worker Python, llama.cpp b12359 et Tesseract.

## Mesures

- **Rappel @1, @3, @8** : le passage attendu figure parmi les k premiers extraits renvoyés (bon fichier et au moins 60 % de ses mots, pour tolérer l'OCR, le découpage et la réécriture des lignes de tableau).
- **Réponses justes** : Ka affirme une réponse (`answer` ou `calcul`), avec toutes les valeurs attendues, aucune valeur interdite, et une citation vérifiée probante.
- **Précision des citations** : stricte (passage attendu) et probante (passage attendu ou passage qui contient la valeur).
- **Refus corrects / à tort** : `missing` et `extracts` comptent comme refus. Un brouillon « non vérifié » reste un refus, compté à part.
- **Latence** : par question et par étape (recherche, reclassement, rédaction, vérification, contrôle).

## Règle

C'est un lot de **contrôle**. Ne pas s'en servir pour entraîner le LoRA, ni pour régler des seuils ou des prompts sur ses échecs : sinon les mesures suivantes ne disent plus rien. Pour régler quelque chose, écrire d'autres questions sur d'autres documents, et garder celui-ci pour mesurer.
