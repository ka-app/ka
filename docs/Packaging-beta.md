# Packaging de la bêta (Windows x64, macOS Apple Silicon)

Ce document décrit comment la bêta est construite, ce que fait l'app au premier lancement, comment fonctionnent les mises à jour et ce qu'il faudra acheter ou configurer pour signer les installeurs.

## 1. Construire

Le workflow `.github/workflows/beta.yml` construit les deux installeurs sur les runners GitHub :

| Déclencheur | Effet |
| --- | --- |
| Actions → **Bêta** → *Run workflow* | Build Windows et macOS, mesures de mémoire en option (case cochée par défaut). |
| `git tag beta-0.2.0-1 && git push origin beta-0.2.0-1` | Même chose, avec mesures. |
| Pull request qui modifie le workflow ou ses scripts | Même chose ; le rapport est posté en commentaire de la PR. |

Sur un tag `beta-*`, les installeurs sont publiés avec leurs empreintes SHA-256 et le rapport VirusTotal dans une release de [ka-app/downloads](https://github.com/ka-app/downloads). Les autres runs les gardent comme **artefacts** (`ka-beta-windows-x64`, `ka-beta-macos-arm64`) pendant 30 jours.

Étapes, identiques à la construction manuelle du README :

1. `npm ci`, puis le worker Python figé par PyInstaller (`tools/build_worker.ps1` ou `tools/build_macos.sh`).
2. `tools/prepare_resources.py` : llama.cpp épinglé et vérifié par l'empreinte publiée par GitHub (processeur, plus **Vulkan** sous Windows avec `--vulkan`, Metal intégré sur Mac), données Tesseract.
3. `tools/notices.py` : licences.
4. `tools/beta_config.mjs` écrit `.build/beta.json` : signature et canal de mise à jour activés seulement si les secrets existent (voir § 4 et 5).
5. `tauri build` : NSIS sous Windows, DMG sous macOS.
6. Mesures : taille de l'installeur et de chaque ressource, puis `tools/measure_ram.py` (voir § 6).

Coût en minutes Actions : gratuit sur un dépôt public ; sur un dépôt privé, les minutes macOS comptent dix fois. Un run complet fait environ 40 à 60 minutes Windows et 40 à 60 minutes macOS. Lancer le workflow à la main, pas à chaque commit.

## 2. Premier lancement

L'écran **Préparer Ka pour cet ordinateur** (`src/Startup.vue`) s'ouvre tant qu'aucun profil n'a été choisi et que des modèles manquent :

- Ka affiche la mémoire, les cœurs, la carte graphique détectée et le moteur qui calculera les réponses.
- Il propose quatre profils, le recommandé est présélectionné.
- **Télécharger les modèles** récupère les fichiers du profil depuis les URL épinglées de `src-tauri/model-catalogue.json` (révision Hugging Face figée). Chaque fichier est vérifié par SHA-256 avant d'être utilisé, les téléchargements interrompus reprennent, chaque connexion est inscrite dans le journal réseau.
- **Plus tard** enregistre le profil sans télécharger. Tout reste disponible dans Réglages → Modèles locaux, y compris l'installation depuis un dossier (mode hors ligne).

### Profils

Détection dans `src-tauri/src/hardware.rs`. La mémoire vient du système (Windows `GlobalMemoryStatusEx`, macOS `sysctl hw.memsize`). Les cartes graphiques viennent de `llama-server --list-devices` lancé avec chaque moteur embarqué, avec 15 secondes au plus pour qu'un pilote défaillant ne bloque rien.

| Profil | Mémoire vive | Modèle de réponse | Téléchargement |
| --- | --- | --- | --- |
| Minimal | moins de 6 Go | aucun (extraits sourcés) | ~1,9 Go |
| Léger | 6 à 12 Go | Qwen3.5 2B | ~3,5 Go |
| Standard | 12 Go et plus | Gemma 4 E2B | ~5,3 Go |
| Confort | 20 Go et plus avec Apple Silicon ou une carte de 6 Go ou plus | Qwen3.5 4B | ~5,0 Go |

Moteur de calcul de la réponse, dans l'ordre : CUDA si le moteur NVIDIA facultatif est installé et que la carte a la mémoire libre, puis **Vulkan** si une carte dédiée a assez de mémoire (taille du modèle × 1,3 + 600 Mo), sinon le processeur. Les puces graphiques intégrées (Intel UHD/Iris, Radeon Graphics des APU) sont ignorées : elles sont rarement plus rapides que le processeur. Sur Apple Silicon, Metal est toujours utilisé. « Processeur seulement » dans les réglages l'empêche. En cas d'échec sur la carte, le processeur prend le relais, comme avant.

Le profil choisi est enregistré dans `profil.json`, dans le dossier de données de l'app. Il fixe le modèle par défaut des coffres qui n'en ont pas choisi et la liste de **Tout installer**.

## 3. Mises à jour, sans télémétrie

- Par défaut, Ka ne contacte **aucun** serveur de mise à jour.
- La case « Me prévenir au démarrage… » (premier lancement, ou Réglages → Coffre → Mises à jour) active une vérification au démarrage. Elle fait une requête HTTPS GET vers un manifeste statique : pas d'identifiant d'installation, pas de statistiques, pas de cookie. La requête est notée dans le journal réseau.
- « Vérifier maintenant » et « Installer » restent manuels. Le paquet téléchargé est refusé si sa signature Ed25519 (clé de l'updater Tauri) ne correspond pas.
- Une bêta sans clé de licence suit le canal sans condition de licence. Un build commercial garde la règle actuelle (licence activée, période de mises à jour).

Le canal n'existe que si le build connaît une URL et une clé publique (variables `COFFRE_UPDATE_URL` et `COFFRE_UPDATE_PUBKEY`). Sinon, l'option n'apparaît pas.

### Mettre en place le canal (quand tu le voudras)

1. Générer la paire de clés une fois, sur ta machine : `npx tauri signer generate -w ~/.tauri/ka.key`. Garder la clé privée hors du dépôt.
2. Dans GitHub, dépôt `coffre` → Settings → Secrets and variables → Actions :
   - secrets `TAURI_SIGNING_PRIVATE_KEY` (contenu du fichier) et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` ;
   - variables `COFFRE_UPDATE_PUBKEY` (contenu de `ka.key.pub`) et `COFFRE_UPDATE_URL` (URL HTTPS du manifeste, par exemple `https://…/ka/latest.json`).
3. Les builds produisent alors `*-setup.exe.sig` et `Coffre.app.tar.gz(.sig)`. Le manifeste `latest.json` suit le format Tauri v2 (`version`, `pub_date`, `platforms.windows-x86_64` / `darwin-aarch64` avec `url` et `signature`).
4. Hébergement : il faut une URL publique pour les fichiers, car un dépôt privé ne sert pas ses fichiers sans authentification. À décider plus tard (Cloudflare R2, un bucket S3…). Tant que rien n'est configuré, la bêta se met à jour en réinstallant.

## 4. Signature Windows : ce qu'il faudra acheter

Sans signature, SmartScreen affiche « Windows a protégé votre ordinateur » : il faut cliquer sur *Informations complémentaires* puis *Exécuter quand même*. C'est acceptable pour une petite bêta, à indiquer aux testeurs.

Options (prix indicatifs, à vérifier au moment de l'achat) :

| Option | Pour qui | Coût indicatif | Remarques |
| --- | --- | --- | --- |
| **Azure Artifact Signing** (ex-Trusted Signing) | entreprise avec historique vérifiable ; individus seulement dans certains pays | ~10 $/mois | Le plus simple en CI. Vérifier l'éligibilité depuis la France avant de payer. |
| **Certum Standard Code Signing in the Cloud** (SimplySign) | particulier ou entreprise | ~100 à 250 €/an | Clé dans le cloud Certum, utilisable en CI via leur outil. Existe aussi en version « Open Source » moins chère, seulement si le code est publié. |
| Certificat OV/IV chez SSL.com, Sectigo… | particulier ou entreprise | ~200 à 400 €/an, plus le service de signature cloud | Depuis 2023, la clé doit être sur un jeton matériel ou un HSM cloud : prévoir l'option cloud (eSigner, KeyLocker) pour la CI. |
| EV | entreprise | ~350 à 600 €/an | Ne donne plus de réputation SmartScreen immédiate : pas utile au départ. |

Branchement dans la CI : définir la variable `WINDOWS_SIGN_COMMAND` (Settings → Variables), par exemple une commande `signtool` ou `trusted-signing-cli` avec `%1` pour le fichier. Tauri l'appelle sur chaque exécutable et sur l'installeur. Les identifiants associés vont dans des **secrets**. Le script local `tools/commercial_windows.ps1` reste valable pour signer sur ta machine avec un certificat installé.

## 5. Signature et notarisation macOS

Sans identité Apple, la CI signe l'app **ad hoc** (`signingIdentity: "-"`), ce qui est obligatoire pour qu'un binaire arm64 démarre. Gatekeeper refusera quand même l'app téléchargée. Depuis macOS 15 Sequoia, le clic droit → Ouvrir ne suffit plus : le testeur ouvre Ka une première fois, ferme l'alerte, puis va dans Réglages Système → Confidentialité et sécurité → « Ouvrir quand même ». Si macOS dit que l'app est « endommagée », `xattr -dr com.apple.quarantine /Applications/Ka.app`. Le pas-à-pas pour les testeurs : https://ka-app.github.io/first-launch.html (PR ka-app/ka-app.github.io#1).

Pour une distribution propre :

1. **Apple Developer Program** : 99 $/an, compte individuel possible.
2. Créer un certificat **Developer ID Application**, l'exporter en `.p12`.
3. Créer un mot de passe d'application pour l'Apple ID (appleid.apple.com) et noter le Team ID.
4. Secrets GitHub : `APPLE_CERTIFICATE` (le `.p12` en base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` (ex. `Developer ID Application: Nom (TEAMID)`), `APPLE_ID`, `APPLE_PASSWORD` (mot de passe d'application), `APPLE_TEAM_ID`.

Tauri importe alors le certificat, signe avec le runtime renforcé, notarise et agrafe le ticket. Le script `tools/build_macos.sh` garde son mode commercial (`COFFRE_COMMERCIAL=1`) avec ses vérifications `codesign`, `spctl` et `stapler`.

Point d'attention pour la notarisation : les binaires embarqués (`llama-server`, dylibs, worker PyInstaller) doivent tous être signés. Le bundler Tauri signe les ressources, mais il faudra le vérifier au premier build signé avec `codesign --verify --deep --strict`.

## 6. Mesures

Chaque run produit `report-windows` et `report-macos` (JSON) et un résumé Markdown (onglet Summary du run, ou commentaire de PR) :

- taille de l'installeur et de chaque dossier de ressources (worker, llama, llama-vulkan, tessdata…) ;
- pic de mémoire du worker ONNX avec recherche, classement, vérification et entités chargés ;
- pic de mémoire de `llama-server` pour Qwen 2B et Gemma 4 E2B, contexte de 8 192 jetons, sur environ 3 000 jetons d'extraits ;
- mémoire de l'app au repos (fenêtre et WebView), après une installation silencieuse sous Windows.

Les runners n'ont pas de carte graphique (Windows : 4 processeurs, 16 Go ; macOS : puce M, 3 cœurs, 7 Go). Les vitesses sont donc des planchers. Sur Apple Silicon, la mémoire prise par Metal se lit surtout dans la hausse de mémoire système.

En local : `python tools/measure_ram.py --resources src-tauri/resources --models .build/models --out .build/ram.json [--app chemin/vers/coffre]`.

### Premières mesures (CI du 1er décembre 2026)

| | Windows x64 (runner 2 processeurs, 8 Go) | macOS Apple Silicon (runner 5 cœurs, 14 Go) |
| --- | --- | --- |
| Installeur | 192 Mo (NSIS, non signé) | 217 Mo (DMG, signé ad hoc) |
| Ressources | 708 Mo, dont worker 558 Mo, llama Vulkan 95 Mo, llama processeur 50 Mo | 408 Mo, dont worker 331 Mo, llama Metal 72 Mo |
| App au repos | 288 Mo | 96 Mo (RSS) |
| Worker ONNX, quatre modèles chargés | 1,8 Go | 1,9 Go |
| llama-server Qwen 2B, 4 900 jetons lus | 2,0 Go, 13,8 jetons/s | 2,8 à 2,9 Go |
| llama-server Gemma 4 E2B | 2,7 Go, 11,4 jetons/s | 4,5 à 4,6 Go |

Pic total estimé (app, worker et rédaction chargés ensemble) : environ 4,1 Go en profil léger et 4,8 Go en profil standard sous Windows. Le profil léger tient donc sur une machine de 8 Go, mais sans grande marge. Le worker est le plus gros poste après le modèle de rédaction : il garde quatre modèles ONNX en mémoire.

Sur le runner Mac (machine virtuelle), Metal était plus lent que le processeur : 6,6 contre 46,5 jetons/s pour Qwen 2B. La carte graphique virtualisée en est probablement la cause. Il faut vérifier sur un vrai Mac avant de garder Metal par défaut.
