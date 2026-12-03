# Banc d'évaluation Ka — integration

Dossier : 53 fichiers, 170 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 154 ms, extraction 2,4 s, vecteurs et noms 14,6 s.

## Mesures principales

| Mesure | Valeur | Base | Écart |
|---|---:|---:|---:|
| Rappel de la recherche @1 (bon passage en tête) | 75,3 % | 73,3 | +2,0 |
| Rappel de la recherche @3 | 87,3 % | 86,0 | +1,3 |
| Rappel de la recherche @8 (extraits montrés) | 96,7 % | 95,3 | +1,4 |
| Bon fichier parmi les 8 extraits | 100,0 % | 100,0 | 0,0 |
| Réponses justes et sourcées (questions avec réponse) | 53,3 % | 48,7 | +4,6 |
| Questions avec réponse où Ka affirme quelque chose | 58,0 % | 54,0 | +4,0 |
| Refus à tort (réponse présente mais non donnée) | 42,0 % | 46,0 | -4,0 |
| Valeur fausse ou absente quand Ka répond | 5,7 % | 9,9 | -4,2 |
| Précision des citations (passage attendu) | 93,3 % | 92,8 | +0,5 |
| Précision des citations (passage attendu ou contenant la valeur) | 93,3 % | 94,0 | -0,7 |
| Refus corrects (questions sans réponse) | 86,1 % | 80,6 | +5,5 |
| Réponses inventées (questions sans réponse) | 13,9 % | 19,4 | -5,5 |
| Brouillon non vérifié proposé sur une question sans réponse | 30,6 % | 22,2 | +8,4 |
| Pièges déjoués | 50,0 % | 41,7 | +8,3 |
| Rang réciproque moyen (MRR) | 0,8 | 0,8 | |

## Latence par question

Médiane 8,8 s, 95e centile 21,8 s, maximum 34,7 s. La première question (16,8 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 97 ms | 127 ms | 186 |
| Reclassement BGE | 1003 ms | 1423 ms | 186 |
| Rédaction (LLM) | 3808 ms | 8209 ms | 152 |
| Vérification NLI | 104 ms | 278 ms | 142 |
| Contrôle « répond à la question » | 892 ms | 1973 ms | 146 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 80 |
| refus à tort | 63 |
| refus correct | 31 |
| valeur manquante ou fausse | 5 |
| réponse inventée | 5 |
| juste mais source non probante | 2 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 59,4 | 40,6 | 83,3 |
| boulot | 40 | 97,1 | 58,8 | 38,2 | 83,3 |
| divers | 9 | 100,0 | 83,3 | 16,7 | 100,0 |
| santé | 34 | 100,0 | 50,0 | 38,5 | 75,0 |
| travaux | 39 | 87,5 | 65,6 | 28,1 | 100,0 |
| voyages | 26 | 100,0 | 10,0 | 85,0 | 83,3 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 94,1 | 35,3 | 58,8 | 85,7 |
| fr | 162 | 97,0 | 55,6 | 39,8 | 86,2 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 97,8 | 54,7 | 42,3 | – |
| refusal | 25 | – | – | – | 96,0 |
| trap | 24 | 84,6 | 38,5 | 38,5 | 63,6 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 61,0 | 39,0 | – |
| courriel | 43 | 90,7 | 48,8 | 41,9 | – |
| note | 50 | 100,0 | 58,0 | 42,0 | – |
| photo (OCR) | 11 | 90,9 | 54,5 | 36,4 | – |
| tableau | 10 | 100,0 | 50,0 | 50,0 | – |
| vocal (transcription) | 10 | 100,0 | 40,0 | 40,0 | – |

## Échecs (75)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q002 | Quand commencent les travaux de la salle de bain ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q004 | Pourquoi le devis de la salle de bain a-t-il changé ? | refus à tort | missing | – | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q014 | Combien coûteraient les deux prises du bureau ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q017 | Quel acompte a été versé pour la cuisine ? | valeur manquante ou fausse | answer | 3 | Acompte de 12000 € TTC versé pour la cuisine |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q025 | Quel disjoncteur est obligatoire dans la salle de bain ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q028 | How much is the revised bathroom quote from the plumber? | refus à tort | missing | – | Les passages retrouvés sont sous le seuil de pertinence. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 6 | Les passages retrouvés sont sous le seuil de pertinence. |
| q032 | Inès est-elle allergique à quelque chose ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q036 | Quel est mon numéro d'adhérent à la mutuelle ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q039 | Que m'a conseillé le médecin pour la tension ? | valeur manquante ou fausse | answer | 1 | Le médecin a conseillé de reprenner la tension une fois par semaine le matin pendant deux mois. |
| q046 | Quels médicaments prend maman ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q047 | Quel nouveau médicament le cardiologue a-t-il ajouté pour maman ? | valeur manquante ou fausse | answer | 4 | Le cardiologue a ajouté Ramipril 5 mg le matin et Kardégic 75 mg pour maman |
| q049 | Quand le prochain rappel de vaccin d'Inès ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q050 | Combien a coûté la couronne au total ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q051 | Quel est mon groupe sanguin ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q052 | What am I allergic to? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q056 | Quel est le montant de l'impôt net sur les revenus 2025 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q061 | Combien coûte l'assurance habitation par an ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q062 | En combien de temps dois-je déclarer un vol à l'assurance habitation ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q068 | Quelle est l'immatriculation de la voiture ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q069 | Avant quelle date faut-il refaire le contrôle technique ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q073 | Quand expire mon passeport ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q075 | Combien coûte le timbre fiscal du passeport ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q076 | Quel est le mot de passe du wifi ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q080 | Combien a été prélevé pour l'échéance du prêt en mars ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q084 | Quel est le budget du projet Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q093 | Quelle est la limite de requêtes API accordée à Brekker ? | refus à tort | extracts | 3 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q096 | Où sont hébergées les données de Brekker ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q097 | Quel préavis pour résilier le contrat Brekker ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | refus à tort | extracts | – | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q101 | Quelle est la valeur d'un titre-restaurant ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q104 | Quel est mon objectif proposé par Sophie pour Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q106 | What is the new launch date for Orion? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q109 | How often does Brekker need a SEPA export? | valeur manquante ou fausse | answer | 2 | Brekker exporte SEPA hebdomadairement le lundi |
| q110 | What are the service credits if the SLA is missed? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q115 | Jusqu'à quand peut-on annuler l'hôtel de Lisbonne gratuitement ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q116 | À quelle heure part le vol pour Lisbonne ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q117 | Quel est mon siège dans l'avion pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q119 | Quelle est l'adresse de l'hôtel à Lisbonne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q120 | Quel restaurant Priya a-t-elle conseillé à Lisbonne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q122 | Quel est le budget du voyage au Japon ? | refus à tort | missing | 2 | Les passages retrouvés sont sous le seuil de pertinence. |
| q123 | Quel ryokan avons-nous réservé à Hakone ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q124 | Faut-il un visa pour aller au Japon ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q125 | Jusqu'à combien sont couverts les frais médicaux au Japon par l'assurance voyage ? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q126 | Quel est le numéro de police de l'assurance voyage ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q127 | Faut-il prendre le JR Pass pour le Japon ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q130 | Which airport do we fly back from in Japan? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q136 | Qui est la maîtresse d'Inès ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est fixé pour fin mars, avec un rappel du cabinet pour fixer la date |
| q163 | Combien coûte la salle de bain chez le plombier ? | refus à tort | extracts | – | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q164 | Quand est prévu le lancement d'Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q168 | Quand expire mon passeport, à moi ? | refus à tort | extracts | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q170 | Quel est mon traitement contre la tension ? | valeur manquante ou fausse | answer | 1 | Le traitement contre la tension est une mesure par semaine le matin pendant 8 semaines |
| q172 | Le devis de la salle de bain a-t-il été annulé ? | juste mais source non probante | answer | – | Le devis de la salle de bain n'a pas été annulé, car il est validé pour 30 jours et le montant TTC est de 8 420,50 € |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | juste mais source non probante | answer | 5 | Le séjour à Lisbonne dure 4 nuits, de 24 avril à 28 avril, selon |
| q177 | Quel est le numéro de réservation de l'hôtel à Kyoto ? | réponse inventée | answer | – | Le numéro de réservation de l'hôtel à Kyoto est KY-30417 |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | Le rendez-vous chez l'orthodontiste est fixé pour le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q180 | Quand expire le passeport d'Inès ? | réponse inventée | answer | – | Le passeport d'Inès expire le 4 juin 2026. |
| q182 | Combien de jours de télétravail ai-je obtenus en plus ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q183 | What rate limit did Brekker originally ask for in their contract summary? | réponse inventée | answer | – | Brekker asked for 1,500 requests per minute. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
