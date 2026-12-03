# Graphe et pages d'entités

## Ce que voit l'utilisateur

- **Graphe** (icône Liens) : carte sur canevas (`src/ForceGraph.vue`). Taille d'un point selon son importance, légende qui sert de filtre (dates, montants et contacts masqués par défaut), recherche qui allume les points trouvés, double-clic ou Entrée pour ouvrir la page. Clavier : flèches, `+`, `−`, `0`, Échap.
- **Page d'entité** (`src/EntityPage.vue`) : doublons probables, phrases des dépôts qui citent l'entité (recopiées, jamais reformulées), chronologie, documents liés, relations à confirmer, co-citations, voisinage, rapprochements suggérés, chemin vers une autre entité. S'ouvre aussi depuis un nom cliqué dans un texte et depuis À trancher.
- **À trancher** (`src/ReviewQueue.vue`) : onglets Noms, Relations et faits, Rapprochements, Historique. Au clavier : `O` oui, `N` non, `S` source, `J`/`K` carte suivante/précédente, `Z` annuler (plusieurs fois de suite).

## Côté Rust (`src-tauri/src/entities.rs`)

| Commande | Rôle |
| --- | --- |
| `entity_page {id}` | Page d'une entité. L'identifiant est résolu même sous un ancien nom ou un autre type. |
| `entity_suggestions {limit}` | Rapprochements du périmètre, trois au plus par entité. |
| `entity_suggest_decide {source,target,accept,kind}` | Relier (lien « ajouté ») ou écarter (retenu dans `graph_links` sous `lié à` / `rejeté`). `undo: true` oublie un refus. |
| `entity_path {from,to}` | Plus court chemin par relations (petgraph A*), avec la preuve de chaque étape. |

- **Nettoyage des noms détectés** (`clean`) : appliqué à la lecture du graphe, donc sans réindexer. Seuls PER/ORG/LOC venus du modèle sont touchés ; un nom classé à la main reste tel quel.
- **Importance** : PageRank sur le graphe non orienté (champ `rank` des nœuds, entre 0 et 1).
- **Rapprochements** : paires sans relation écrite, citées dans au moins deux mêmes dépôts avec un recouvrement d'au moins un tiers du plus petit des deux, ou partageant au moins trois voisins (Adamic-Adar ≥ 1,5) et un dépôt. La relation proposée dépend des types et se change avant d'accepter.
- **Doublons** (`people.rs`) : même nom écrit autrement, écritures proches, prénom seul, nom seul, initiale, sigle, forme juridique. Chaque carte montre une phrase par nom.
- **Cache** : `graph::build` et `people::overview` gardent leur dernier résultat tant que `total_changes()` de la connexion ne bouge pas. Toute écriture passe par cette connexion.

## Ordres de grandeur (600 notes, build release)

Construction du graphe ≈ 0,45 s la première fois ; page d'entité ≈ 20 ms et rapprochements ≈ 10 ms ensuite. Carte : 2 000 nœuds et 6 000 liens à ≈ 20 ms par image en rendu logiciel.

## Limites connues

- Résumé extractif : aucune phrase rédigée par le modèle.
- Les relations écrites viennent de règles françaises (« travaille chez », « a rejoint », « est client de »…) ; le reste n'est que co-citation.
- Les pointillés passent en traits fins au-delà de 400 liens visibles (coût du dessin).
