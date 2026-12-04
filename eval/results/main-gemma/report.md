# Banc d'évaluation Ka — main-gemma

Dossier : 53 fichiers, 104 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, gemma, writer, writer_large. Rédacteur : `gemma`. Système : windows.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 484 ms, extraction 5,3 s, vecteurs et noms 17,5 s.

## Mesures principales

| Mesure | Valeur |
|---|---:|
| Rappel de la recherche @1 (bon passage en tête) | 80,7 % |
| Rappel de la recherche @3 | 92,0 % |
| Rappel de la recherche @8 (extraits montrés) | 100,0 % |
| Bon fichier parmi les 8 extraits | 100,0 % |
| Réponses justes et sourcées (questions avec réponse) | 66,0 % |
| Questions avec réponse où Ka affirme quelque chose | 69,3 % |
| Refus à tort (réponse présente mais non donnée) | 30,7 % |
| Valeur fausse ou absente quand Ka répond | 4,8 % |
| Précision des citations (passage attendu) | 92,0 % |
| Précision des citations (passage attendu ou contenant la valeur) | 93,8 % |
| Refus corrects (questions sans réponse) | 94,4 % |
| Réponses inventées (questions sans réponse) | 5,6 % |
| Brouillon non vérifié proposé sur une question sans réponse | 13,9 % |
| Pièges déjoués | 62,5 % |
| Rang réciproque moyen (MRR) | 0,9 |

## Latence par question

Médiane 3,1 s, 95e centile 4,3 s, maximum 11,2 s. La première question (11,2 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 167 ms | 182 ms | 186 |
| Reclassement BGE | 2364 ms | 3081 ms | 186 |
| Rédaction (LLM) | 273 ms | 561 ms | 154 |
| Vérification NLI | 153 ms | 389 ms | 148 |
| Contrôle « répond à la question » | 70 ms | 116 ms | 148 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 99 |
| refus à tort | 46 |
| refus correct | 34 |
| valeur manquante ou fausse | 5 |
| réponse inventée | 2 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 75,0 | 25,0 | 100,0 |
| boulot | 40 | 100,0 | 67,6 | 26,5 | 100,0 |
| divers | 9 | 100,0 | 83,3 | 16,7 | 100,0 |
| santé | 34 | 100,0 | 61,5 | 30,8 | 75,0 |
| travaux | 39 | 100,0 | 65,6 | 31,2 | 100,0 |
| voyages | 26 | 100,0 | 50,0 | 50,0 | 100,0 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 100,0 | 41,2 | 47,1 | 100,0 |
| fr | 162 | 100,0 | 69,2 | 28,6 | 93,1 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 100,0 | 67,9 | 29,2 | – |
| refusal | 25 | – | – | – | 100,0 |
| trap | 24 | 100,0 | 46,2 | 46,2 | 81,8 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 70,7 | 29,3 | – |
| courriel | 43 | 100,0 | 53,5 | 41,9 | – |
| note | 50 | 100,0 | 78,0 | 20,0 | – |
| photo (OCR) | 11 | 100,0 | 72,7 | 18,2 | – |
| tableau | 10 | 100,0 | 30,0 | 70,0 | – |
| vocal (transcription) | 10 | 100,0 | 70,0 | 20,0 | – |

## Échecs (53)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q008 | Combien de m² contient un carton de carrelage ? | valeur manquante ou fausse | answer | 1 | Un carton de carrelage contient 4 carreaux |
| q009 | Quand l'électricien a-t-il mis aux normes le tableau électrique ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q010 | Combien a coûté la mise aux normes du tableau électrique ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q018 | Quelle est la garantie du plan de travail en chêne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q021 | Combien ai-je payé chez Brico Atlantique le 2 mars ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q030 | Peut-on se rétracter de la commande de cuisine ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q034 | Combien la mutuelle m'a-t-elle remboursé pour la couronne ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q037 | Quelle était ma tension le 24 février ? | refus à tort | missing | 2 | Les passages retrouvés sont sous le seuil de pertinence. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q039 | Que m'a conseillé le médecin pour la tension ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q042 | Combien de séances de kiné m'ont été prescrites ? | valeur manquante ou fausse | answer | 1 | Dix séances de kiné ont été prescrites |
| q049 | Quand le prochain rappel de vaccin d'Inès ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q051 | Quel est mon groupe sanguin ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q056 | Quel est le montant de l'impôt net sur les revenus 2025 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q062 | En combien de temps dois-je déclarer un vol à l'assurance habitation ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q064 | Quel est le taux de notre prêt immobilier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q075 | Combien coûte le timbre fiscal du passeport ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q076 | Quel est le mot de passe du wifi ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q101 | Quelle est la valeur d'un titre-restaurant ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q106 | What is the new launch date for Orion? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q107 | How many backend engineers did finance approve? | valeur manquante ou fausse | answer | 1 | Finance a approuvé deux ingénieurs backend supplémentaires pour l'équipe de Londres, à commencer en avril |
| q108 | Which subsidiaries are covered by the Brekker pilot? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q109 | How often does Brekker need a SEPA export? | valeur manquante ou fausse | answer | 2 | L'équipe comptable de Brekker a besoin d'une exportation SEPA directe tous les lundis |
| q110 | What are the service credits if the SLA is missed? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q116 | À quelle heure part le vol pour Lisbonne ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q117 | Quel est mon siège dans l'avion pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q124 | Faut-il un visa pour aller au Japon ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q127 | Faut-il prendre le JR Pass pour le Japon ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q136 | Qui est la maîtresse d'Inès ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q163 | Combien coûte la salle de bain chez le plombier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q165 | Quel est mon salaire brut mensuel ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q170 | Quel est mon traitement contre la tension ? | valeur manquante ou fausse | answer | 1 | Elle veut que vous repreniez la tension une fois par semaine le matin pendant deux mois |
| q172 | Le devis de la salle de bain a-t-il été annulé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | La première consultation chez l'orthodontiste est le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q182 | Combien de jours de télétravail ai-je obtenus en plus ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q186 | Combien de bouffées de Ventoline maman peut-elle prendre par jour ? | réponse inventée | answer | – | Elle peut prendre 8 bouffées par jour |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
