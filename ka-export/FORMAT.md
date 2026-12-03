# Coffre v1

Le format et l’outil d’export indépendant sont disponibles sous licence Apache-2.0. L’outil ouvre la base en lecture seule et demande le secret dans le terminal.

```text
ka-export "Mon coffre" "Export en clair"
ka-export "Mon coffre" "Export récupéré" --recovery
```

Verrouiller le coffre avant l’export. Le dossier de destination doit être nouveau. La casse du mot de passe est significative. La phrase BIP39 anglaise contient douze mots. L’application produit les noms de sortie à partir de l’UUID du dépôt et du nom de fichier d’origine.

## Enveloppe et fichiers

- `coffre.json` porte la version 1 et deux enveloppes de la même clé de données de 32 octets. Les champs `salt` et `wrapped` utilisent le mot de passe. Les champs `recovery_salt` et `recovery` utilisent la phrase de récupération. Les valeurs binaires sont encodées en hexadécimal.
- Dérivation Argon2id v19, mémoire de 65 536 Kio, trois passes, parallélisme 1, sels de 16 octets. Chaque enveloppe et chaque blob utilise XChaCha20-Poly1305 avec un nonce aléatoire de 24 octets préfixé au texte chiffré authentifié, sans données associées.
- `vault.db` utilise SQLCipher 4, pages de 4 Kio, avec la clé de données brute. `PRAGMA user_version` identifie le schéma. L’exporteur lit les versions 1 à 6. La version 5 conserve les faits proposés et les décisions de relecture dans `sourced_facts`.
- `blobs/<sha256>` contient le fichier d’origine chiffré. Le nom est le SHA-256 du contenu d’origine, ce qui permet la déduplication. Les noms des blobs révèlent l’égalité de deux fichiers identiques.
- `items` contient les UUID, titres, types, noms d’origine, dates Unix et empreintes. `notes.body` contient la note saisie en schéma 2. L’exporteur reconstitue une note de schéma 1 en joignant ses passages dans l’ordre `chunks.ord`.
- Les tables FTS, vecteurs, mentions et métadonnées sont dérivées. Elles ne sont pas nécessaires à la lecture des originaux. Les sauvegardes suivent le même format. `.lock` sert au verrouillage interprocessus ; une sauvegarde fermée peut ne pas en avoir, et l’exporteur n’en crée pas dans la source.


Le schéma 3 conserve le texte corrigé des vocaux dans `voice_edits` et les classifications manuelles dans `annotations`. L’exporteur joint le fichier `<UUID>-transcription.txt` aux originaux des vocaux corrigés.

## Schéma v4 et préparation du compagnon de capture

La version 4 conserve le chiffrement des fichiers et de la base. Chaque dépôt peut référencer un espace ; un parent nul désigne un espace racine. Un dépôt ancien sans espace reste visible dans tout le coffre. Les notes et carnets sont du Markdown UTF-8 dans la table notes. Les références de carnet conservent l’identifiant du dépôt, une copie du passage, sa page et son début en secondes. Une preuve devenue introuvable reste lisible dans l’export.

Pour le futur compagnon, l’enveloppe binaire existante contient un nonce aléatoire de 24 octets suivi du contenu chiffré par XChaCha20-Poly1305, tag de 16 octets compris. Une capture mobile v1 devra utiliser une clé de transfert de 32 octets propre à l’appairage. Le texte ou le média et ses métadonnées (version du protocole, identifiant unique de capture, type, date de capture et espace facultatif) seront authentifiés ensemble à l’intérieur de l’enveloppe. Le PC vérifiera le tag, dédupliquera l’identifiant puis réenveloppera les octets avec la clé du coffre. L’appairage, le transport et le client mobile relèvent de la V2.

## Schéma v6

`spaces.isolated` marque un Espace isolé. La vue `space_tree` ne descend pas dans un Espace isolé, `sealed_spaces` liste ce que « Tout le coffre » ne voit pas et `space_domain` donne le côté de la cloison de chaque Espace. L’isolement est un filtre de lecture, pas un second chiffrement : l’export complet contient tous les dépôts.

`space_pages` conserve les notes libres de la page Aperçu et le dernier résumé (donnée dérivée, effacée quand les cloisons changent). `graph_links` conserve les liens confirmés, rejetés ou ajoutés à la main. Les fichiers CSV, TSV et Excel ont le type `tableau`. L’exporteur indépendant restitue les originaux ; les notes de la page Aperçu et les liens corrigés ne sont pas encore exportés.
