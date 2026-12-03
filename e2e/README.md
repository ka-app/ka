# Tests de bout en bout

Ces scénarios pilotent **la vraie application** : binaire Tauri, cœur Rust, base chiffrée, WebKitGTK.
Les scénarios 01 à 05 tournent en français (`App.launch(nom, { locale: "fr" })`, la valeur par défaut) avec le guide
d'accueil déjà vu et un profil de machine déjà choisi ; `06-langue` lance l'interface en anglais.

Rien n'est simulé côté cœur, sauf trois choses :

- les **fenêtres natives** (choisir un fichier, un dossier, où enregistrer) reçoivent des réponses préparées ;
- l'**écran de réponse rédigée** (« chaque phrase est vérifiée dans sa source ») exige le rédacteur local :
  le test rejoue une réponse construite à partir des **vrais passages** renvoyés par le cœur ;
- les **modèles** ne sont pas installés : la recherche passe par le plein texte, le graphe par les règles
  (dates, montants, rôles, projets) et une personne classée à la main.

L'interception se fait au niveau du transport IPC (`fetch` vers `ipc://localhost/…`), sans toucher au code de
l'application. Chaque scénario lance l'application avec son propre dossier de données (`COFFRE_DATA_DIR`) et
`COFFRE_OFFLINE=1`.

## Ce qui est couvert

| Fichier | Parcours |
| --- | --- |
| `01-vault` | création, phrase de récupération, verrouillage, mauvais mot de passe, ouverture par la phrase, rechargement de l'interface, redémarrage |
| `02-depots` | note tapée, fichiers (Markdown, PDF, courriel, CSV), format refusé, Ctrl+O, doublon, lecture d'un PDF, dossier entier, glisser-déposer, suppression |
| `03-questions` | réponse avec passages et source citée, cloison d'un Espace isolé, « Demander plutôt ? », refus, pouces, réponse vérifiée et carnet |
| `04-graphe` | carte dessinée, recherche d'un nœud, lien proposé confirmé puis rejeté, lien manuel, preuve d'un lien, onglets, Espace isolé |
| `06-langue` | Ka en anglais : guide d'accueil, réponse par extraits, refus traduit, graphe et page d'entité sans reste de français, passage au français depuis les Réglages et langue transmise au cœur |
| `05-export` | export d'un dépôt, export refusé dans le coffre, sauvegarde chiffrée vérifiée, export complet, restauration |

## Lancer en local (Linux)

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libayatana-appindicator3-dev \
  librsvg2-dev libdbus-1-dev libxdo-dev libssl-dev pkg-config webkit2gtk-driver xvfb
cargo install tauri-driver --locked
npm ci
bash e2e/setup-worker.sh      # worker Python léger, avant la compilation (Tauri copie src-tauri/resources)
npm run e2e:build             # interface + binaire debug avec l'interface embarquée
xvfb-run -a npm run e2e       # ou : xvfb-run -a node e2e/run.mjs graphe  (un seul fichier)
```

Sans `xvfb-run`, la fenêtre s'ouvre sur l'écran. En cas d'échec, une capture et le journal de tauri-driver
sont écrits dans `.build/e2e/` (et publiés comme artefact par la CI).

`KA_E2E_BINARY` permet de viser un autre binaire, `TAURI_DRIVER` un autre pilote.

## Écrire un scénario

`e2e/lib/app.mjs` fournit `App.launch(nom)`, puis :

- `createVault()`, `unlock()`, `submit(texte)` pour les parcours courants ;
- `click(nom)`, `button(nom)`, `find(css, texte)`, `text(texte, { within })` cherchent par texte visible ou nom
  accessible, comme un utilisateur ;
- `dialogs(...chemins)` prépare les réponses des prochaines fenêtres natives (`null` = Annuler) ;
- `call(op, args)` appelle le cœur avec la session ouverte, pour préparer un état ; `stub(op, valeur)` remplace
  une réponse du cœur (à réserver aux écrans qui exigent les modèles) ;
- `settle()` attend la fin de l'indexation.

Windows et macOS n'ont pas de pilote WebDriver pour leur moteur web dans Tauri 2 (macOS) ou demandent
`msedgedriver` (Windows) : `tools/test_desktop.py` reste le test de fumée Windows.
