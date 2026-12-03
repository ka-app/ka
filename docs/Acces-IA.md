# Accès des IA externes — conception

Un espace organise les documents. Son réglage de diffusion démarre sur **Fermé**. Un document sans espace, une provenance inconnue et un espace isolé restent fermés. Le propriétaire déverrouille Coffre pour autoriser une connexion identifiée, sur une liste explicite d’espaces, jusqu’à une date donnée.

## Décider avant de rechercher

Dans le schéma 6, la vue locale autorise le propriétaire à entrer dans un Espace isolé. Pour une connexion externe, refuser cet Espace et ses descendants même si la requête fournit explicitement leur identifiant. Appliquer ce refus aussi aux accès directs à une source, aux citations, aux exports et aux données mises en cache. Renvoyer la même réponse que pour un identifiant inconnu.

Un carnet contient une copie du texte et conserve la référence de provenance après un déplacement ou un changement de cloison. Avant toute lecture externe, parcourir cette filiation même lorsque la citation est masquée dans l’interface. Une référence perdue, y compris dans un ancien coffre, impose le niveau Fermé. Les copies manuelles ne sont pas traçables de manière fiable.

Le cœur Rust calcule la règle la plus stricte entre ancêtres, sous-espace, document et toutes ses sources transitives. L’ordre est Fermé, Me demander, Ouvert. Une racine fermée interdit donc l’ouverture d’un enfant. L’écran de réglage affiche la règle effective et son origine au propriétaire.

Filtrer avant FTS, recherche vectorielle, classement et graphe. Appliquer le même filtre aux suggestions, titres, noms d’espaces, nombres de résultats et liens entrants. Un identifiant fermé et un identifiant inexistant donnent la même réponse. Pour une recherche vide, répondre « Rien trouvé dans le périmètre autorisé ».

## Autoriser un envoi

Pour Me demander, construire l’aperçu intégral sur le PC. Afficher exactement le texte, les citations et les métadonnées qui seront envoyés. L’utilisateur peut retirer des champs, annuler ou approuver cet appel pour cette connexion. Recalculer les droits avant d’envoyer les octets approuvés. Verrouillage, expiration ou révocation annulent une requête en attente. Même en mode Ouvert, limiter les champs et la quantité au besoin de la requête.

Les appels sont en lecture seule. Le modèle et les documents ne peuvent modifier les droits. Les instructions incluses dans un document restent des données. Le journal chiffré local enregistre quand, à quelle connexion et quels extraits sont partis. Les clients externes ne peuvent le lire. À la révocation, avertir que le destinataire peut conserver ce qu’il a déjà reçu.

Les carnets, notes, graphes, chronologies et résumés héritent de toutes leurs sources. Un déplacement, un changement de droits ou une suppression invalide le cache et les droits dérivés. Préserver la filiation des collages internes. Un utilisateur peut retranscrire de mémoire ou coller depuis une autre application. La provenance devient alors incertaine. Fermer ces notes par défaut et demander une revue explicite avant diffusion. La similarité textuelle ne suffit pas à reconstituer leur filiation.

## Clients et trajet des données

- Claude Desktop peut lancer une extension MCP locale, sous réserve des réglages administrateur. Les extraits reviennent au client et peuvent intégrer le contexte traité par Anthropic. [Extensions locales Claude Desktop](https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop)
- ChatGPT se connecte à un serveur distant. Secure MCP Tunnel peut relier un serveur privé aux produits pris en charge. Les extraits traversent alors le tunnel jusqu’au service OpenAI. Les permissions de création, de test et de publication varient selon le forfait et la politique du workspace. [Connexion de serveurs MCP dans ChatGPT](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt)
- VS Code accepte un serveur local stdio après configuration et autorisation. Les extraits retournent à VS Code, qui peut les envoyer au fournisseur du modèle sélectionné. [Serveurs MCP dans VS Code](https://code.visualstudio.com/docs/agent-customization/mcp-servers)

## Tests d’acceptation du futur connecteur

1. Comparer deux coffres différant uniquement par un espace fermé contenant un marqueur. Vérifier recherche, pagination, comptes, graphe, suggestions, erreurs et différences temporelles.
2. Référencer le marqueur par identifiant direct, alias, carnet ouvert et citation indirecte. Aucune sortie ne doit révéler son existence.
3. Pendant la prévisualisation, révoquer, expirer, verrouiller, déplacer le document ou fermer son parent. Vérifier zéro octet transmis.
4. Retirer un extrait et un nom dans l’aperçu. Comparer les octets reçus et le journal avec l’aperçu approuvé. Un nouvel appel exige sa propre décision.
5. Inclure dans le texte une fausse autorisation de lire le journal ou de modifier les politiques. Tester l’usurpation d’une autre connexion et vérifier le refus dans le cœur Rust.
6. Fermer une source utilisée par un résumé et une chronologie en cache. Vérifier l’invalidation transitive après redémarrage et après réutilisation d’un ancien identifiant.
7. Tester copies internes, collages externes, cycles de filiation et disparition de la dernière preuve. Une provenance inconnue doit bloquer la transmission automatique.
