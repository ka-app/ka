# Architecture de Coffre (Guide vivant & sans jargon)

> **Version décrite :** Coffre `0.2.0` · Schéma de base `v6` · Mis à jour le 29 novembre 2026  
> **But de ce document :** comprendre facilement comment chaque morceau de Coffre fonctionne et à quoi il sert, même sans connaître tous les termes techniques — et pouvoir le faire évoluer à chaque nouvelle version.

---

## 1. Vue d'ensemble : comment les morceaux travaillent ensemble

Imagine Coffre comme une **maison sécurisée avec 4 pièces** qui tournent toutes **sur ton ordinateur** (rien ne part sur Internet sauf quand tu cliques explicitement pour télécharger un modèle ou vérifier une mise à jour) :

1. **La vitrine (`src/` — Vue 3)** : ce que tu vois et sur quoi tu cliques. Elle ne stocke rien et ne fait aucun calcul IA.
2. **Le chef d'orchestre (`src-tauri/src/` — Rust / Tauri)** : le cerveau principal. Il chiffre, range, filtre tes espaces, cherche dans la base, vérifie les calculs et commande les moteurs IA.
3. **Le coffre-fort sur le disque (`Mon coffre/`)** : ta base de données chiffrée (`vault.db`) + tes fichiers originaux chiffrés (`blobs/`).
4. **Les 2 ouvriers spécialisés (processus séparés / *sidecars*)** :
   - **`ka-worker.exe` (Python)** : lit les PDF, fait l'OCR sur les images, lit Excel/CSV/e-mails, transcrit l'audio et fait tourner les 4 petits modèles IA spécialisés.
   - **`llama-server.exe` (llama.cpp)** : fait tourner le modèle de langage (LLM) qui rédige la réponse en français.

```mermaid
flowchart TB
    subgraph UI["1. Interface utilisateur (Vue 3 + TypeScript · src/)"]
        Rail["Rail des Espaces et cloisons\n(SpaceRail.vue · Overview.vue)"]
        Champ["Champ unique & micro\n(App.vue · HorizonField.vue)"]
        Vues["Réponse, Visionneuse PDF/Audio,\nCarnets, Graphe, À trancher"]
    end

    subgraph CORE["2. Cœur applicatif (Rust + Tauri · src-tauri/src/)"]
        Main["Point d'entrée & file de fond\n(main.rs)"]
        VaultMod["Chiffrement & stockage\n(vault.rs · spaces.rs)"]
        SearchMod["Recherche, Calculs & Preuves\n(retrieval.rs · calc.rs · evidence.rs)"]
        GraphMod["Graphe & Atelier vocal\n(graph.rs · voice.rs)"]
        PoolMod["Chef des moteurs (TTL 150 s)\n(engine.rs)"]
        CommMod["Essai 14j, Licence & Mises à jour\n(commercial.rs)"]
    end

    subgraph DISK["3. Coffre sur le disque (100% chiffré)"]
        Header["coffre.json\n(clé enveloppée Argon2id)"]
        DB[("vault.db (SQLCipher v6)\nNotes, index FTS5, vecteurs,\nespaces, faits, liens")]
        Blobs[("blobs/\nFichiers originaux chiffrés\nXChaCha20-Poly1305")]
    end

    subgraph SIDECARS["4. Moteurs locaux isolés (éteints après 150 s d'inactivité)"]
        Worker["ka-worker.exe (Python · --serve)\nPDF · OCR · Excel/CSV · E-mail\nVAD + Parakeet/Whisper\n4 modèles ONNX (Harrier, NER, BGE, NLI)"]
        Llama["llama-server.exe (HTTP 127.0.0.1)\nGemma 4 E2B / Qwen3.5 2B ou 4B\nGPU si VRAM libre, sinon CPU"]
    end

    subgraph EXT["Outils externes & Réseau (uniquement sur clic explicite)"]
        Export["ka-export.exe\n(Open source Apache 2.0\nlit le coffre sans l'app)"]
        Net["Internet (journalisé dans reseau.log)\nHugging Face (modèles SHA-256)\nCanal HTTPS (mises à jour signées)"]
        Paddle["commerce/paddle.mjs (côté marchand)\nWebhook Paddle -> Licence Ed25519 -> E-mail"]
    end

    UI <-->|"Commandes internes Tauri"| Main
    Main --> VaultMod
    Main --> SearchMod
    Main --> GraphMod
    Main --> CommMod
    SearchMod --> PoolMod
    Main --> PoolMod

    VaultMod <--> Header
    VaultMod <--> DB
    VaultMod <--> Blobs
    Export -.->|"Lecture seule sans lock-in"| DISK

    PoolMod <-->|"JSONL (stdin/stdout)"| Worker
    PoolMod <-->|"HTTP local + clé aléatoire"| Llama

    PoolMod -.->|"Téléchargement demandé"| Net
    CommMod -.->|"Vérif. MAJ demandée"| Net
    Paddle -.->|"Clé copiée par l'utilisateur"| CommMod
```

---

## 2. Parcours 1 : Que se passe-t-il quand tu déposes quelque chose ?

Quand tu tapes une note, glisses un PDF / Excel / e-mail / image, ou enregistres un vocal : **le dépôt est instantané** (enregistré chiffré tout de suite), puis l'intelligence travaille tranquillement en arrière-plan.

```mermaid
flowchart LR
    Input["Tu déposes\nNote · PDF · Image\nAudio · Excel/CSV · E-mail"] --> Save["1. Sauvegarde immédiate\n(vault.rs)\nEmpreinte SHA-256 (anti-doublon)\nChiffrement XChaCha20 -> blobs/"]
    Save --> Queue["2. File de fond\n(main.rs · work)"]

    Queue --> Extract["3. Extraction du texte\n(ka-worker.exe)\nPDF: PDFium + zones surlignage\nImage/Scan: PP-OCRv6 / Tesseract\nAudio: Silero VAD + Parakeet/Whisper\nTableau: CSV/XLSX ligne par ligne"]

    Extract --> Split["4. Découpage en passages\n(chunks dans vault.db)\n+ Index mots-clés FTS5 (racines FR)"]

    Split --> Enrich1["5. Index de sens\nModèle Harrier 270M\n-> vecteurs int8 (sqlite-vec)"]
    Split --> Enrich2["6. Repérage des noms\nModèle BERT NER\n-> Personnes, Lieux, Organisations"]
    Split --> Enrich3["7. Extraction légère (Rust)\nFaits À trancher (tarif, décision,\nengagement) + Liens du graphe"]

    Enrich1 --> Ready["Prêt pour la recherche,\nles Carnets et le Graphe"]
    Enrich2 --> Ready
    Enrich3 --> Ready
```

> **Détail des formats, du dédoublonnage, de la file avec reprise et du dossier surveillé :** [Ingestion.md](Ingestion.md) (`src-tauri/src/ingest.rs`). Le coffre est relâché pendant la lecture d'un fichier : l'interface reste utilisable pendant un long OCR ou une transcription.

> **Pourquoi pas de gros LLM à l'ingestion ?** Parce que les petits modèles spécialisés (`Harrier`, `NER`) tournent vite sur CPU sans faire chauffer le PC, et ne risquent pas d'inventer des informations dans tes documents originaux.

---

## 3. Parcours 2 : Que se passe-t-il quand tu poses une question ?

C'est le cœur anti-hallucination de Coffre. Chaque question passe par **deux filtres de sécurité (Porte 1 et Porte 2)**, et une voie spéciale si c'est un calcul.

```mermaid
flowchart TD
    Q["Ta question (texte ou vocal)\n+ Espace actif (ou Tout le coffre)"] --> Scope["1. Cloisonnement SQL (spaces.rs)\nFiltre sur l'Espace et ses sous-dossiers\n(Les Espaces isolés sont toujours exclus\nde Tout le coffre)"]

    Scope --> Hybrid["2. Double recherche en parallèle\nA. Mots-clés exacts & racines FR (FTS5)\nB. Sens proche par vecteurs (sqlite-vec)\n-> Fusion RRF (garde les 40 meilleurs passages)"]

    Hybrid --> Gate1["3. PORTE 1 : Reranker (BGE-reranker-v2-m3)\nRelit chaque passage face à la question\net lui donne une vraie note de pertinence"]

    Gate1 -->|"Meilleure note trop basse"| Missing["Réponse honnête :\nPas trouvé dans ton coffre\n+ liste des passages les plus proches"]

    Gate1 -->|"Passages pertinents (top 8)"| Branch{"Question de calcul ?\n(calc.rs)"}

    Branch -->|"Oui"| CalcLLM["Le LLM propose uniquement\nl'opération et les nombres\n+ leurs sources [P1]"]
    CalcLLM --> CalcCheck["Rust vérifie que CHAQUE nombre\nest écrit mot pour mot dans la source\npuis fait le calcul lui-même"]
    CalcCheck --> Show["Affichage final\nPhrases + badges [1] [2]\nClic -> PDF surligné ou audio à la seconde\nBouton: Enregistrer dans un Carnet"]

    Branch -->|"Non (question normale)"| LLM["4. Rédaction locale (llama-server)\nGemma 4 E2B / Qwen3.5 2B ou 4B\nUne phrase courte par ligne + marqueur [P1]"]

    LLM -->|"Répond PAS_TROUVE"| Missing
    LLM -->|"Texte rédigé"| Gate2["5. PORTE 2 : Vérification NLI\n(mDeBERTa-v3-base-mnli-xnli)\nVérifie CHAQUE phrase face à son passage cité"]

    Gate2 -->|"Extrait exact ou NLI OK"| Verified["Phrase affichée normalement\navec citation cliquable [1]"]
    Gate2 -->|"Non prouvée par la source"| Grayed["Phrase grisée Non vérifiée\n(Si plus d'1/3 échoue -> bascule\nsur les extraits bruts surlignés)"]

    Verified --> Show
    Grayed --> Show
```

---

## 4. Guide sans jargon : à quoi sert chaque terme technique ?

| Terme technique | Traduction en français simple | À quoi ça sert dans Coffre | Fichiers |
| --- | --- | --- | --- |
| **Tauri** | L'enveloppe qui transforme une interface web en vraie app Windows/Mac légère | Permet d'avoir une belle interface en Vue 3 avec un moteur rapide en Rust (beaucoup plus léger qu'Electron). | `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs` |
| **Vue 3** | L'outil qui dessine les écrans | Affiche le rail des espaces, le champ de saisie, les PDF surlignés, le graphe, les réglages. | `src/*.vue` |
| **Rust** | Le langage du moteur principal | Très rapide et sûr : gère le chiffrement, la base de données, la recherche, les cloisons et la sécurité. | `src-tauri/src/*.rs` |
| **Sidecar** | Un petit programme séparé lancé à côté de l'app | Isoler Python (`ka-worker.exe`) et le LLM (`llama-server.exe`) : si l'un plante, l'app ne crashe pas ; et au bout de 150 s sans usage, on les ferme pour libérer la RAM. | `src-tauri/src/engine.rs` |
| **SQLCipher** | Une base de données SQLite entièrement chiffrée | Stocke tout ce qui est structuré (`vault.db`) : tes notes, les passages découpés, les espaces, les entités, les index. Illisible sans ton mot de passe. | `src-tauri/src/vault.rs` |
| **Blob + XChaCha20-Poly1305** | Tes vrais fichiers originaux rangés dans un coffre chiffré | Chaque PDF, photo ou audio importé est chiffré puis stocké dans `blobs/` sous le nom de son empreinte SHA-256 (ce qui évite automatiquement les doublons). | `src-tauri/src/vault.rs` |
| **Argon2id & BIP39** | Serrure renforcée + clé de secours 12 mots | `Argon2id` transforme ton mot de passe en clé impossible à deviner vite. `BIP39` génère ta phrase de récupération de 12 mots si tu oublies le mot de passe. | `src-tauri/src/vault.rs` |
| **Keyring (Trousseau OS)** | Le coffre à mots de passe de Windows / macOS | Option facultative pour rouvrir Coffre sans retaper ton mot de passe à chaque fois. | `src-tauri/src/vault.rs` |
| **FTS5 + Stemmer FR** | Recherche par mots-clés intelligente en français | Trouve les mots exacts et leurs variantes (*contrat / contrats / contractuel*) grâce aux racines françaises (`rust-stemmers`), même sans aucun modèle IA installé. | `src-tauri/src/vault.rs`, `retrieval.rs` |
| **Embedding (Vecteur)** | Une « empreinte de sens » en chiffres | Le modèle `Harrier 270M` transforme chaque passage en 640 nombres. Deux phrases qui veulent dire la même chose sans utiliser les mêmes mots auront des nombres proches. | `tools/worker.py`, `retrieval.rs` |
| **sqlite-vec** | Moteur de recherche de vecteurs dans SQLite | Permet de retrouver très vite les passages dont le *sens* est proche de ta question, directement dans `vault.db`. | `src-tauri/src/vault.rs`, `retrieval.rs` |
| **RRF** | Fusion de classements (*Reciprocal Rank Fusion*) | Mélange intelligemment les résultats trouvés par **mots-clés (FTS5)** et ceux trouvés par **sens (vecteurs)** pour garder le meilleur des deux mondes. | `src-tauri/src/retrieval.rs` |
| **Reranker (Porte 1)** | Un examinateur exigeant qui relit les 40 premiers candidats | Plus lent que la recherche initiale mais beaucoup plus précis : il décide si oui ou non le coffre contient vraiment de quoi répondre (sinon : « Pas trouvé »). | `tools/worker.py`, `retrieval.rs` |
| **LLM (`llama-server`)** | L'IA qui rédige la réponse en français | Lit uniquement les 8 meilleurs passages fournis par Coffre et écrit une réponse courte en citant `[P1]`, `[P2]`. Ne connaît rien d'autre et n'a pas accès à Internet. | `src-tauri/src/engine.rs` |
| **NLI (Porte 2)** | Le « vérificateur de mensonges » indépendant | Un petit modèle spécialisé (`mDeBERTa`) compare chaque phrase écrite par le LLM au passage cité. Si la source ne prouve pas la phrase → la phrase est grisée « Non vérifiée ». | `tools/worker.py`, `retrieval.rs` |
| **OCR (`PP-OCRv6` / `Tesseract`)** | Lecture de texte sur une image ou un PDF scanné | Transforme une photo ou un scan en texte cherchable et garde la position exacte des mots pour les surligner. | `tools/worker.py` |
| **VAD (`Silero VAD`)** | Détecteur de voix / coupe-silence | Repère les moments où quelqu'un parle dans un vocal avant de l'envoyer à Parakeet ou Whisper (évite que l'IA n'invente du texte sur du silence). | `tools/worker.py` |
| **NER (Entités)** | Repérage automatique des noms propres | Trouve automatiquement les Personnes, Organisations et Lieux dans tes textes pour alimenter le Graphe et l'Ontologie. | `tools/worker.py`, `graph.rs` |
| **Espaces & Cloisons (`isolated`)** | Dossiers souples + dossiers strictement étanches | Un espace normal filtre ta vue mais reste relié dans « Tout le coffre ». Un espace **isolé** est une cloison étanche : rien n'en sort vers « Tout le coffre » ni vers un autre dossier. | `src-tauri/src/spaces.rs` |
| **Carnet de synthèse (`notebook_refs`)** | Note éditable aux citations vivantes | Permet de sauvegarder une réponse ou des extraits, d'écrire autour, de cocher des `- [ ]`, et de cliquer `[1]` pour rouvrir la preuve exacte (exportable en Markdown sourcé). | `src/NoteEditor.vue`, `vault.rs` |
| **À trancher (`sourced_facts`)** | Boîte de validation des faits et liens proposés | Repère automatiquement des tarifs, décisions, engagements et liens entre entités ; c'est toi qui confirmes ou rejettes avec la source sous les yeux. | `src-tauri/src/evidence.rs`, `src/ReviewView.vue` |
| **Ed25519 (Licence hors ligne)** | Signature cryptographique infalsifiable | Permet à Coffre de vérifier que ta clé de licence est authentique **sans jamais se connecter à un serveur**. | `src-tauri/src/commercial.rs`, `commerce/paddle.mjs` |

---

## 5. Les modèles IA locaux (catalogue `src-tauri/model-catalogue.json`)

Tous les modèles sont téléchargés **uniquement sur ton accord** (avec vérification d'empreinte SHA-256) ou importés depuis un dossier local.

| Clé | Modèle | Taille approx. | Rôle en une phrase | Où il tourne |
| --- | --- | --- | --- | --- |
| `search` | Harrier OSS v1 270M (ONNX) | ~364 Mo | Comprend le *sens* des passages et de ta question | `ka-worker` (CPU) |
| `entities` | BERT Multilingual NER (ONNX) | ~181 Mo | Repère Personnes, Lieux et Organisations | `ka-worker` (CPU) |
| `rank` | BGE Reranker v2 M3 (ONNX) | ~588 Mo | **Porte 1** : classe les passages et bloque les hors-sujet | `ka-worker` (CPU) |
| `verify` | mDeBERTa v3 MNLI/XNLI (ONNX) | ~355 Mo | **Porte 2 (NLI)** : vérifie chaque phrase de la réponse | `ka-worker` (CPU) |
| `parakeet` | Parakeet Ultra Q8_0 (GGUF) | ~740 Mo | Dictée rapide 25 langues européennes (détection auto) | `ka-worker` (CPU) |
| `voice_hq` | Whisper Small (CTranslate2) | ~486 Mo | Dictée alternative avec choix de langue + vocabulaire perso | `ka-worker` (CPU) |
| `gemma` | Gemma 4 E2B (GGUF) | ~3,1 Go | Modèle de rédaction par défaut | `llama-server` (GPU ou CPU) |
| `writer` | Qwen3.5 2B (GGUF) | ~1,28 Go | Modèle de rédaction léger (machines 8 Go RAM) | `llama-server` (GPU ou CPU) |
| `writer_large` | Qwen3.5 4B (GGUF) | ~2,74 Go | Modèle de rédaction avancé (profil 16 Go+ RAM) | `llama-server` (GPU ou CPU) |

---

## 6. Carte rapide du dépôt : où modifier quoi ?

| Si tu veux modifier… | Va voir ici |
| --- | --- |
| L'écran principal, les raccourcis clavier, le flux global | `src/App.vue`, `src/HorizonField.vue`, `src/intent.ts` |
| Le rail des Espaces, les couleurs, les cloisons | `src/SpaceRail.vue`, `src/Overview.vue`, `src-tauri/src/spaces.rs` |
| Les Carnets de synthèse et l'édition de notes | `src/NoteEditor.vue`, `src-tauri/src/vault.rs` |
| L'affichage des PDF surlignés, images, tableaux, audio | `src/SourceView.vue`, `src/DocumentExtract.vue`, `src/AudioPlayer.vue`, `src/VoiceEditor.vue` |
| Le Graphe, l'Ontologie et « À trancher » | `src/GraphView.vue`, `src/GraphCanvas.vue`, `src/OntologyView.vue`, `src/ReviewView.vue`, `src/EvidenceView.vue`, `src-tauri/src/graph.rs`, `evidence.rs` |
| La recherche hybride, les seuils, les calculs vérifiés | `src-tauri/src/retrieval.rs`, `src-tauri/src/calc.rs` |
| Les moteurs IA, le timeout 150 s, le GPU, les téléchargements | `src-tauri/src/engine.rs`, `src-tauri/model-catalogue.json`, `tools/worker.py`, `tools/tables.py` |
| La base SQLCipher, le chiffrement, les migrations de schéma | `src-tauri/src/vault.rs`, `ka-export/FORMAT.md`, `ka-export/src/main.rs` |
| L'essai 14 j, la licence Ed25519, l'updater, Paddle | `src-tauri/src/commercial.rs`, `commerce/paddle.mjs`, `tools/local_release.ps1` |
| Les benchmarks et tests automatisés | `tools/bench_*.py`, `tools/test_desktop.py`, `src-tauri/src/tests.rs` |

---

## 7. Comment faire évoluer ce schéma (prochaines briques prévues)

Quand on ajoutera de nouvelles fonctionnalités, il suffira de mettre à jour les diagrammes ci-dessus et d'ajouter une ligne ici :

- [ ] **Export Word (`.docx`) sourcé** : brique d'export à côté de l'export Markdown dans `vault.rs` / `NoteEditor.vue`.
- [ ] **Calibration finale des seuils & benchmarks** : ajuster les seuils reranker/NLI et documenter les scores de référence (`eval/`).
- [ ] **Distribution production Win + macOS** : signature Authenticode production, notarisation Apple Silicon, mise en prod de `commerce/paddle.mjs` et du manifeste HTTPS.
- [ ] **V1.1 — Serveur MCP local (`coffre-mcp`)** : un nouveau connecteur en lecture seule qui se branche sur le Cœur Rust pour permettre à Cursor / Claude Code d'interroger les espaces non isolés.
- [ ] **V2.0 — Compagnon mobile léger** : nouvelle boîte en amont du coffre (`Mobile -> enveloppe XChaCha20 -> dossier synchro / LAN -> PC déchiffre & traite`), format d'enveloppe déjà préparé dans `ka-export/FORMAT.md`.
