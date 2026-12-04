# Banc d'évaluation Ka — verification-gemma

Dossier : 53 fichiers, 104 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, gemma, writer, writer_large. Rédacteur : `gemma`. Système : windows.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 296 ms, extraction 3,5 s, vecteurs et noms 16,6 s.

## Mesures principales

| Mesure | Valeur | Base | Écart |
|---|---:|---:|---:|
| Rappel de la recherche @1 (bon passage en tête) | 78,0 % | 80,7 | -2,7 |
| Rappel de la recherche @3 | 91,3 % | 92,0 | -0,7 |
| Rappel de la recherche @8 (extraits montrés) | 100,0 % | 100,0 | 0,0 |
| Bon fichier parmi les 8 extraits | 100,0 % | 100,0 | 0,0 |
| Réponses justes et sourcées (questions avec réponse) | 68,7 % | 66,0 | +2,7 |
| Questions avec réponse où Ka affirme quelque chose | 74,0 % | 69,3 | +4,7 |
| Refus à tort (réponse présente mais non donnée) | 26,0 % | 30,7 | -4,7 |
| Valeur fausse ou absente quand Ka répond | 7,2 % | 4,8 | +2,4 |
| Précision des citations (passage attendu) | 85,2 % | 92,0 | -6,8 |
| Précision des citations (passage attendu ou contenant la valeur) | 87,5 % | 93,8 | -6,3 |
| Refus corrects (questions sans réponse) | 88,9 % | 94,4 | -5,5 |
| Réponses inventées (questions sans réponse) | 11,1 % | 5,6 | +5,5 |
| Brouillon non vérifié proposé sur une question sans réponse | 16,7 % | 13,9 | +2,8 |
| Pièges déjoués | 62,5 % | 62,5 | 0,0 |
| Rang réciproque moyen (MRR) | 0,9 | 0,9 | |

## Latence par question

Médiane 3,5 s, 95e centile 4,9 s, maximum 11,5 s. La première question (11,5 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 166 ms | 173 ms | 186 |
| Reclassement BGE | 2846 ms | 3929 ms | 186 |
| Rédaction (LLM) | 278 ms | 539 ms | 153 |
| Vérification NLI | 149 ms | 380 ms | 145 |
| Contrôle « répond à la question » | 70 ms | 125 ms | 145 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 103 |
| refus à tort | 39 |
| refus correct | 32 |
| valeur manquante ou fausse | 8 |
| réponse inventée | 4 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 81,2 | 15,6 | 100,0 |
| boulot | 40 | 100,0 | 76,5 | 14,7 | 83,3 |
| divers | 9 | 100,0 | 83,3 | 16,7 | 100,0 |
| santé | 34 | 100,0 | 57,7 | 34,6 | 62,5 |
| travaux | 39 | 100,0 | 68,8 | 28,1 | 100,0 |
| voyages | 26 | 100,0 | 45,0 | 50,0 | 100,0 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 100,0 | 58,8 | 29,4 | 100,0 |
| fr | 162 | 100,0 | 69,9 | 25,6 | 86,2 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 100,0 | 70,8 | 23,4 | – |
| refusal | 25 | – | – | – | 92,0 |
| trap | 24 | 100,0 | 46,2 | 53,8 | 81,8 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 70,7 | 26,8 | – |
| courriel | 43 | 100,0 | 55,8 | 37,2 | – |
| note | 50 | 100,0 | 82,0 | 14,0 | – |
| photo (OCR) | 11 | 100,0 | 72,7 | 18,2 | – |
| tableau | 10 | 100,0 | 50,0 | 50,0 | – |
| vocal (transcription) | 10 | 100,0 | 80,0 | 10,0 | – |

## Échecs (51)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q008 | Combien de m² contient un carton de carrelage ? | valeur manquante ou fausse | answer | 1 | Un carton de carrelage contient 4 carreaux |
| q009 | Quand l'électricien a-t-il mis aux normes le tableau électrique ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q018 | Quelle est la garantie du plan de travail en chêne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q021 | Combien ai-je payé chez Brico Atlantique le 2 mars ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q030 | Peut-on se rétracter de la commande de cuisine ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q031 | À quoi suis-je allergique ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q034 | Combien la mutuelle m'a-t-elle remboursé pour la couronne ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q037 | Quelle était ma tension le 24 février ? | refus à tort | missing | 2 | Les passages retrouvés sont sous le seuil de pertinence. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 6 | Les passages retrouvés sont sous le seuil de pertinence. |
| q039 | Que m'a conseillé le médecin pour la tension ? | valeur manquante ou fausse | answer | 1 | Le médecin veut que vous repreniez la tension une fois par semaine le matin pendant deux mois et une mesure par semaine le matin pendant 8 s |
| q040 | Quel inhalateur m'a été prescrit et à quelle dose maximale ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q042 | Combien de séances de kiné m'ont été prescrites ? | valeur manquante ou fausse | answer | 1 | Dix séances de kiné ont été prescrites |
| q051 | Quel est mon groupe sanguin ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q056 | Quel est le montant de l'impôt net sur les revenus 2025 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q059 | Quelle est la franchise de mon assurance habitation ? | valeur manquante ou fausse | answer | 2 | La franchise de l'assurance habitation est de 150 € |
| q062 | En combien de temps dois-je déclarer un vol à l'assurance habitation ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | valeur manquante ou fausse | answer | 1 | Le lancement est repoussé au 12 mai 2026 Le 15 mars est abandonné |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q107 | How many backend engineers did finance approve? | valeur manquante ou fausse | answer | 1 | Finance a approuvé deux ingénieurs backend supplémentaires pour l'équipe de Londres, à commencer en avril |
| q108 | Which subsidiaries are covered by the Brekker pilot? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q109 | How often does Brekker need a SEPA export? | valeur manquante ou fausse | answer | 2 | L'équipe comptable de Brekker a besoin d'une exportation SEPA directe tous les lundis |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q115 | Jusqu'à quand peut-on annuler l'hôtel de Lisbonne gratuitement ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q116 | À quelle heure part le vol pour Lisbonne ? | valeur manquante ou fausse | answer | 5 | Le vol pour Lisbonne est à 07:05:00 +0200 |
| q117 | Quel est mon siège dans l'avion pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q124 | Faut-il un visa pour aller au Japon ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q126 | Quel est le numéro de police de l'assurance voyage ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q127 | Faut-il prendre le JR Pass pour le Japon ? | refus à tort | missing | 2 | Les passages retrouvés sont sous le seuil de pertinence. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q136 | Qui est la maîtresse d'Inès ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est fin mars |
| q151 | Quelle est la date de l'entretien annuel de l'an prochain ? | réponse inventée | answer | – | L'entretien annuel avec Sophie est prévu le 19 février 2026 |
| q163 | Combien coûte la salle de bain chez le plombier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q165 | Quel est mon salaire brut mensuel ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | refus à tort | missing | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q170 | Quel est mon traitement contre la tension ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q172 | Le devis de la salle de bain a-t-il été annulé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | La première consultation chez l'orthodontiste est le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q182 | Combien de jours de télétravail ai-je obtenus en plus ? | refus à tort | extracts | 3 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q186 | Combien de bouffées de Ventoline maman peut-elle prendre par jour ? | réponse inventée | answer | – | Elle peut prendre 8 bouffées par jour |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
