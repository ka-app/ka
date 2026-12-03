"""Banc de développement de la chaîne recherche → réponse (fictif, longs documents).

Ce lot sert à régler et à comparer la chaîne. Ce n'est pas un lot de contrôle : le banc
indépendant du dossier eval/ ne doit pas servir à régler les seuils.

Chaque document est écrit comme un vrai dépôt : comptes rendus longs, titres suivis de lignes
courtes, courriels, notes dictées. Les dossiers voisins (Cobalt / Doline, 2025 / 2026) servent de
leurres. `python tools/banc_chaine/corpus.py <dossier>` écrit les fichiers et questions.jsonl.
"""
import json
import sys
from pathlib import Path

FILLER_COBALT = (
    "La séance s’ouvre par un tour de table sur l’avancement général. Chaque responsable de lot rappelle "
    "les difficultés rencontrées depuis la dernière réunion, notamment la disponibilité des salles d’essai, "
    "le retard de deux fournisseurs de connectique et la surcharge de l’équipe qualité pendant les congés. "
    "Le comité rappelle que les comptes rendus doivent être diffusés sous huit jours et que les décisions "
    "ne sont valables qu’une fois inscrites au registre. Une discussion assez longue porte ensuite sur "
    "l’organisation des astreintes, sans décision à ce stade, puis sur la mise à jour du tableau de bord "
    "partagé, que plusieurs participants jugent trop chargé. Il est proposé de regrouper les indicateurs "
    "par lot et de supprimer les courbes qui ne sont plus suivies. "
)

DOCS = {
    "Comité Cobalt 14 mars.md": (
        "Comité de pilotage Cobalt — 14 mars 2026\n\n"
        "Présents : Lise Mavrel (cheffe de projet), Thierry Vasseur (CTO), Nadia Ferrand (qualité), Paul Ostier (achats).\n\n"
        + FILLER_COBALT
        + "Après ce long échange, Paul Ostier présente l’état des achats. Le fournisseur retenu pour les "
        "capteurs est la société Valmont Industrie, choisie contre deux concurrents pour son délai de livraison. "
        "La commande porte sur 340 capteurs livrés en deux fois. Le second envoi est attendu pour la semaine 19. "
        + FILLER_COBALT
        + "Nadia Ferrand signale enfin que le taux de défauts mesuré sur la dernière série est de 2,4 %, contre "
        "1,1 % sur la série précédente. Elle demande un audit du poste de soudure avant le 30 avril.\n\n"
        "Décisions\n\n"
        "La mise en production est reportée au 2 juin 2026. Le budget d’essais supplémentaire est refusé.\n\n"
        "Prochain comité : 11 avril 2026."
    ),
    "Comité Doline 14 mars.md": (
        "Comité de pilotage Doline — 14 mars 2026\n\n"
        "Présents : Hugo Brenel (chef de projet), Thierry Vasseur (CTO), Inès Galo (qualité).\n\n"
        + FILLER_COBALT
        + "Hugo Brenel présente l’état des achats. Le fournisseur retenu pour les capteurs est la société "
        "Orvane, choisie pour son prix. La commande porte sur 120 capteurs livrés en une fois.\n\n"
        "Inès Galo indique que le taux de défauts de la dernière série est de 0,8 %.\n\n"
        "Décisions\n\n"
        "La mise en production est confirmée au 18 mai 2026.\n\n"
        "Prochain comité : 9 avril 2026."
    ),
    "Budget Cobalt.md": (
        "Budget du projet Cobalt\n\n"
        "Budget 2025\n\n"
        "Montant validé : 41 500 euros\n\n"
        "Budget 2026\n\n"
        "Montant validé : 48 000 euros\n\n"
        "Réserve pour imprévus\n\n"
        "6 % du montant annuel, débloquée par le CTO uniquement."
    ),
    "Budget Doline.md": (
        "Budget du projet Doline\n\n"
        "Budget 2026\n\n"
        "Montant demandé : 30 000 euros (en attente de validation)"
    ),
    "Re retard livraison capteurs.eml.txt": (
        "De : Lise Mavrel\nÀ : Paul Ostier\nObjet : Re: retard livraison capteurs\n\n"
        "Bonjour Paul,\n\n"
        "Valmont Industrie vient de m’appeler : le second envoi de capteurs glisse de la semaine 19 à la semaine 22, "
        "à cause d’une pénurie de résine. Ils proposent une remise de 5 % sur la facture en compensation. "
        "Je n’ai rien accepté pour l’instant, on en parle au prochain comité.\n\n"
        "Lise"
    ),
    "Travaux cuisine.md": (
        "Travaux de la cuisine\n\n"
        "Le plombier, M. Ricard, passe le mardi 7 avril à 8 h pour déplacer l’arrivée d’eau. "
        "Il faut couper l’eau au compteur la veille au soir, le compteur est dans le placard sous l’escalier.\n\n"
        "Devis de la menuiserie Aubel : 6 850 euros TTC pour les meubles bas et le plan de travail en chêne. "
        "Acompte de 30 % versé le 2 mars. Le solde est dû à la pose.\n\n"
        "Le carreleur n’a pas encore envoyé son devis. Relancer après Pâques.\n\n"
        "Couleur choisie pour les murs : vert sauge, référence 2471 chez Peintures Lorin."
    ),
    "Travaux salle de bain.md": (
        "Salle de bain (projet pour l’an prochain)\n\n"
        "Idée : remplacer la baignoire par une douche à l’italienne. Pas de devis pour le moment. "
        "Budget envisagé autour de 9 000 euros, à confirmer."
    ),
    "Pixel vétérinaire.md": (
        "Pixel (chat)\n\n"
        "Clinique vétérinaire des Tilleuls, Dr Samson.\n\n"
        "Vaccin typhus-coryza fait le 3 avril 2026. Rappel prévu dans un an.\n"
        "Poids à la dernière visite : 4,6 kg.\n"
        "Vermifuge : tous les trois mois, prochain en juillet.\n\n"
        "Allergie connue au poulet, croquettes au saumon uniquement."
    ),
    "Contrat de location atelier.md": (
        "Contrat de location — atelier de la rue des Forges\n\n"
        "Article 1 — Objet. Le bailleur loue au preneur un atelier de 85 m² situé 14 rue des Forges.\n\n"
        "Article 2 — Durée. Le bail est conclu pour trois ans à compter du 1er septembre 2025.\n\n"
        "Article 3 — Loyer. Le loyer mensuel est fixé à 1 240 euros hors charges, payable le 5 de chaque mois. "
        "Les charges font l’objet d’une provision mensuelle de 95 euros régularisée chaque année.\n\n"
        "Article 4 — Dépôt de garantie. Le preneur verse un dépôt de garantie égal à deux mois de loyer hors charges.\n\n"
        "Article 5 — Travaux. Le preneur ne peut percer les murs porteurs ni modifier la façade sans accord écrit du bailleur.\n\n"
        "Article 6 — Assurance. Le preneur s’assure contre l’incendie et le dégât des eaux et en justifie chaque année.\n\n"
        "Article 7 — Résiliation. Le preneur peut résilier le bail à tout moment avec un préavis de trois mois, "
        "par lettre recommandée. Le bailleur ne peut résilier qu’à l’échéance triennale, avec un préavis de six mois."
    ),
    "Voyage Lisbonne.md": (
        "Voyage à Lisbonne\n\n"
        "Vol aller le 12 mai à 7 h 40 depuis Nantes, vol TP 471. Retour le 17 mai à 21 h 05.\n\n"
        "Hôtel Casa do Rio, quartier de l’Alfama, réservation au nom de Camille Roux, numéro de confirmation 88412. "
        "Petit déjeuner inclus. Arrivée possible à partir de 14 h.\n\n"
        "À voir : le tram 28 tôt le matin, la librairie Bertrand, le monastère des Hiéronymites (fermé le lundi).\n\n"
        "Dîner réservé le 14 mai chez Tasca do Chico à 20 h 30 pour quatre personnes."
    ),
    "Voyage Porto (annulé).md": (
        "Voyage à Porto — annulé\n\n"
        "Le voyage prévu en mars est annulé, remboursement de 312 euros reçu le 20 février."
    ),
    "Réunion parents école.md": (
        "Réunion parents-professeurs du 19 janvier, classe de CM1 de Jules.\n\n"
        "Madame Okafor, l’institutrice, trouve que Jules progresse bien en lecture mais qu’il doit revoir les tables "
        "de multiplication, surtout celles de 7 et de 8. La classe de découverte aura lieu du 23 au 27 mars dans le Vercors, "
        "coût restant à charge des familles : 145 euros. Penser à fournir un certificat médical avant le 1er mars.\n\n"
        "Prochaine réunion en juin, date à fixer."
    ),
    "Note vocale idée appli.md": (
        "Alors euh j’ai eu une idée en marchant, ce serait une appli pour partager les outils entre voisins, "
        "genre la perceuse, l’échelle, tout ça. On l’appellerait Prêtoutil peut-être. Le plus dur c’est la confiance, "
        "donc il faudrait une caution, disons vingt euros, rendue quand l’outil revient. J’en ai parlé à Karim, "
        "il est partant pour faire le design mais pas avant septembre."
    ),
    "Recette tarte aux poireaux.md": (
        "Tarte aux poireaux de mamie\n\n"
        "Pour six personnes : une pâte brisée, quatre poireaux, deux œufs, 20 cl de crème, 100 g de comté râpé.\n\n"
        "Faire fondre les poireaux émincés 20 minutes à feu doux avec une noix de beurre. "
        "Mélanger les œufs, la crème et le comté, ajouter les poireaux. "
        "Cuire 35 minutes à 190 °C."
    ),
    "Assurance habitation.md": (
        "Assurance habitation — Mutuelle Alvéa\n\n"
        "Contrat numéro H-55021-B. Franchise de 150 euros pour un dégât des eaux, 300 euros pour un vol. "
        "Les objets de valeur sont couverts jusqu’à 8 000 euros au total. "
        "L’échéance annuelle est le 1er octobre ; la résiliation doit être envoyée un mois avant."
    ),
    "Entretien annuel Nadia.md": (
        "Entretien annuel — Nadia Ferrand — 2 février 2026\n\n"
        "Bilan : Nadia a mis en place le contrôle des soudures sur Cobalt et formé deux techniciens. "
        "Elle souhaite suivre une formation en métrologie au second semestre. "
        "Objectif 2026 : faire passer le taux de défauts sous 1,5 %. Pas d’augmentation décidée ce jour ; "
        "la question sera revue en juin."
    ),
}

DOCS.update({
    "Porto trip notes.md": (
        "Porto trip — October\n\n"
        "Flight TO 3417 leaves Paris Orly on 9 October at 10:15 and lands in Porto at 11:50 local time.\n\n"
        "We stay at Casa da Ribeira, near the river. Check-in after 3 pm, booking reference RB-2290. "
        "Breakfast is not included.\n\n"
        "Must see: Livraria Lello (book tickets online, 8 euros each), the Dom Luís I bridge at sunset, "
        "and a port cellar tour in Vila Nova de Gaia. Taylor's tour is closed on Sundays."
    ),
    "Séjour Sevilla.md": (
        "Séjour à Sevilla (Séville) avec Maëlle\n\n"
        "Train depuis Madrid le 3 février, départ 8 h 05, arrivée 10 h 41. Billets Renfe, voiture 6, places 12 et 13.\n\n"
        "Logement : appartement calle Feria, code de la boîte à clés 4417. Le propriétaire s’appelle Javier.\n\n"
        "Visite de l’Alcázar réservée le 4 février à 9 h 30. L’entrée de la cathédrale coûte 13 euros."
    ),
    "Équipe support.md": (
        "Organisation de l’équipe support\n\n"
        "Claire Dumont gère les remboursements clients et valide les avoirs au-delà de 200 euros.\n\n"
        "Claude Dumas s’occupe des comptes professionnels et des contrats annuels.\n\n"
        "Marc Lenoir assure l’astreinte du week-end en janvier ; Marc Leroy la reprend en février.\n\n"
        "La boîte partagée support@ est relevée par Claire le matin et par Claude l’après-midi."
    ),
    "Voitures du foyer.md": (
        "Voitures\n\n"
        "La Clio (immatriculée FR-552-KD) est à Julien. Son contrôle technique expire le 14 mai 2026. "
        "Assurance chez Alvéa, contrat AUTO-7781.\n\n"
        "La 308 (immatriculée GH-903-LT) est à moi. Contrôle technique valable jusqu’au 2 novembre 2027. "
        "Vidange faite à 84 000 km, la prochaine à 99 000 km."
    ),
    "Team offsite.eml.txt": (
        "From: Priya Shah\nTo: Team\nSubject: Offsite planning\n\n"
        "Hi all,\n\n"
        "The offsite will take place on 12 March in Lyon, at the Halle Tony Garnier meeting rooms. "
        "Budget is capped at 4,500 euros for the whole team. Please send your dietary requirements to Tom before 1 March.\n\n"
        "Daniel will present the Q1 roadmap; I will run the retrospective.\n\n"
        "Priya"
    ),
    "Médicaments maman.md": (
        "Traitements de maman\n\n"
        "Lévothyrox 75 µg le matin à jeun.\n"
        "Amlodipine 5 mg le soir.\n"
        "Le Doliprane seulement en cas de douleur, 1 g maximum par prise.\n\n"
        "Le cardiologue, Dr Benali, la revoit le 22 juin. L’endocrinologue, Dr Morel, a demandé une prise de sang avant la fin mai."
    ),
})

DOCS.update({
    "Dépenses vacances été.csv": (
        "Date;Poste;Montant;Payé par\n"
        "2026-07-04;Location maison Ardèche;1450;Sophie\n"
        "2026-07-05;Courses Intermarché;186,40;Julien\n"
        "2026-07-08;Canoë Vallon-Pont-d’Arc;96;Sophie\n"
        "2026-07-10;Restaurant La Treille;132,50;Julien\n"
        "2026-07-12;Essence retour;78,90;Julien\n"
    ),
    "Devis chaudière.eml": (
        "From: Atelier Thermique Martel <contact@martel-thermique.example>\nTo: Camille\nSubject: Devis remplacement chaudière\n"
        "Date: Tue, 10 Feb 2026 09:12:00 +0100\nContent-Type: text/plain; charset=utf-8\n\n"
        "Bonjour,\n\n"
        "Suite à notre visite, voici notre proposition pour le remplacement de votre chaudière gaz par une pompe à chaleur air-eau.\n\n"
        "Montant total : 11 900 euros TTC, dont 4 000 euros d’aide MaPrimeRénov’ déduite directement.\n\n"
        "Délai d’intervention : trois semaines après signature. L’offre est valable jusqu’au 31 mars.\n\n"
        "Cordialement,\nPierre Martel"
    ),
    "Notes réunion copro.md": (
        "Assemblée générale de copropriété — 18 novembre\n\n"
        "Le ravalement de façade est voté pour un montant de 86 000 euros, réparti selon les tantièmes. "
        "Notre part est estimée à 2 300 euros, appelée en deux fois (avril et octobre).\n\n"
        "La demande d’installation de bornes électriques au parking est reportée à la prochaine assemblée, faute de devis comparables.\n\n"
        "Le syndic Foncia est reconduit pour un an. M. Haddad est élu président du conseil syndical, à la place de Mme Lefort."
    ),
})

DOCS.update({
    "London weekend.md": (
        "London weekend\n\n"
        "Eurostar 9014 leaves Paris Nord on Friday 6 March at 8:01, arrives London St Pancras at 9:30.\n\n"
        "Hotel: The Hoxton Holborn, two nights, booking 77-KQ-310. Oyster cards are in the blue envelope.\n\n"
        "Saturday: Tate Modern in the morning, musical Hamilton at 7:30 pm (seats J14 and J15)."
    ),
    "Roma viaggio.md": (
        "Roma — viaggio di primavera\n\n"
        "Volo AZ 331 da Parigi il 18 aprile alle 6:50, arrivo a Fiumicino alle 9:00.\n\n"
        "Appartamento in via dei Coronari, codice del portone 2864. Visita ai Musei Vaticani prenotata il 19 aprile alle 10:00."
    ),
})

# kind: answer (valeurs attendues dans les phrases vérifiées, source attendue, valeurs interdites) ou refusal (aucune réponse affichée).
QUESTIONS = [
    ("answer", "Quel fournisseur a été retenu pour les capteurs de Cobalt ?", "Comité Cobalt 14 mars", ["Valmont"]),
    ("answer", "Combien de capteurs Cobalt a commandés ?", "Comité Cobalt 14 mars", ["340"]),
    ("answer", "Quel est le taux de défauts de la dernière série Cobalt ?", "Comité Cobalt 14 mars", ["2,4"]),
    ("answer", "Quand aura lieu la mise en production de Cobalt ?", "Comité Cobalt 14 mars", ["2 juin"]),
    ("answer", "Quand est le prochain comité Cobalt ?", "Comité Cobalt 14 mars", ["11 avril"]),
    ("answer", "Qui est le fournisseur des capteurs de Doline ?", "Comité Doline 14 mars", ["Orvane"]),
    ("answer", "Quel est le budget 2026 de Cobalt ?", "Budget Cobalt", ["48 000"]),
    ("answer", "Quel était le budget de Cobalt en 2025 ?", "Budget Cobalt", ["41 500"]),
    ("answer", "Qui peut débloquer la réserve pour imprévus de Cobalt ?", "Budget Cobalt", ["CTO"]),
    ("answer", "Pourquoi le second envoi de capteurs est-il en retard ?", "Re retard livraison capteurs.eml", ["résine"]),
    ("answer", "Quelle remise propose Valmont Industrie ?", "Re retard livraison capteurs.eml", ["5"]),
    ("answer", "Quand passe le plombier ?", "Travaux cuisine", ["7 avril"]),
    ("answer", "Où est le compteur d’eau ?", "Travaux cuisine", ["escalier"]),
    ("answer", "Combien coûte le devis de la menuiserie Aubel ?", "Travaux cuisine", ["6 850"]),
    ("answer", "Quelle couleur a été choisie pour les murs de la cuisine ?", "Travaux cuisine", ["sauge"]),
    ("answer", "Quand Pixel a-t-il été vacciné ?", "Pixel vétérinaire", ["3 avril"]),
    ("answer", "Combien pèse Pixel ?", "Pixel vétérinaire", ["4,6"]),
    ("answer", "À quoi Pixel est-il allergique ?", "Pixel vétérinaire", ["poulet"], ["saumon"]),
    ("answer", "Quel est le loyer de l’atelier ?", "Contrat de location atelier", ["1 240"]),
    ("answer", "Quel préavis pour résilier le bail de l’atelier ?", "Contrat de location atelier", ["trois mois"]),
    ("answer", "Quelle est la surface de l’atelier de la rue des Forges ?", "Contrat de location atelier", ["85"]),
    ("answer", "Quel est le numéro de confirmation de l’hôtel à Lisbonne ?", "Voyage Lisbonne", ["88412"]),
    ("answer", "À quelle heure part le vol pour Lisbonne ?", "Voyage Lisbonne", ["7 h 40"]),
    ("answer", "Quel jour le monastère des Hiéronymites est-il fermé ?", "Voyage Lisbonne", ["lundi"]),
    ("answer", "Quand a lieu la classe de découverte de Jules ?", "Réunion parents école", ["23"]),
    ("answer", "Quelles tables de multiplication Jules doit-il revoir ?", "Réunion parents école", ["7"]),
    ("answer", "Qui va faire le design de l’appli de prêt d’outils ?", "Note vocale idée appli", ["Karim"]),
    ("answer", "Combien de temps faut-il cuire la tarte aux poireaux ?", "Recette tarte aux poireaux", ["35"]),
    ("answer", "Quelle est la franchise pour un dégât des eaux ?", "Assurance habitation", ["150"]),
    ("answer", "Quel objectif de taux de défauts pour Nadia en 2026 ?", "Entretien annuel Nadia", ["1,5"]),
    ("refusal", "Quel est le budget 2027 de Cobalt ?", None, []),
    ("refusal", "Quel est le montant validé du budget Doline ?", None, []),
    ("refusal", "Combien coûte le devis du carreleur ?", None, []),
    ("refusal", "Quel est le prix de la douche à l’italienne selon le devis ?", None, []),
    ("refusal", "Quand Pixel a-t-il été vacciné contre la rage ?", None, []),
    ("refusal", "Quel était le numéro de confirmation de l’hôtel pour Porto en mars ?", None, []),
    ("refusal", "À quelle heure partait le vol pour Porto en mars ?", None, []),
    ("refusal", "Quelle augmentation a été accordée à Nadia ?", None, []),
    # La note dit « date à fixer » : le dire, en citant la note, est une bonne réponse.
    ("answer", "Quelle est la date de la réunion de juin ?", "Réunion parents école", ["fix"]),
    ("refusal", "Combien de capteurs a commandés le projet Ambre ?", None, []),
    ("refusal", "Quelle remise Lise a-t-elle acceptée ?", None, []),
    ("refusal", "Quel est le code du portail de l’atelier ?", None, []),
]


QUESTIONS += [
    ("answer", "When does the flight to Porto leave?", "Porto trip notes", ["10:15"]),
    ("answer", "Quelle est la référence de réservation à Porto ?", "Porto trip notes", ["RB-2290"]),
    ("answer", "Combien coûte l’entrée de la Livraria Lello ?", "Porto trip notes", ["8"]),
    ("answer", "Is breakfast included at the hotel in Porto?", "Porto trip notes", ["not|pas"]),
    ("answer", "Quel est le code de la boîte à clés à Séville ?", "Séjour Sevilla", ["4417"]),
    ("answer", "À quelle heure arrive le train à Séville ?", "Séjour Sevilla", ["10 h 41"]),
    ("answer", "How much is the cathedral ticket in Seville?", "Séjour Sevilla", ["13"]),
    ("answer", "Quand est la visite de l’Alcázar ?", "Séjour Sevilla", ["4 février"]),
    ("answer", "Qui valide les avoirs au-delà de 200 euros ?", "Équipe support", ["Claire"], ["Claude Dumas"]),
    ("answer", "De quoi s’occupe Claude Dumas ?", "Équipe support", ["professionnels"]),
    ("answer", "Qui assure l’astreinte du week-end en février ?", "Équipe support", ["Leroy"], ["Lenoir"]),
    ("answer", "Quand expire le contrôle technique de la Clio ?", "Voitures du foyer", ["14 mai"], ["2 novembre"]),
    ("answer", "Jusqu’à quand le contrôle technique de la 308 est-il valable ?", "Voitures du foyer", ["2 novembre"], ["14 mai"]),
    ("answer", "À quel kilométrage est prévue la prochaine vidange de la 308 ?", "Voitures du foyer", ["99 000"]),
    ("answer", "Where will the offsite take place?", "Team offsite.eml", ["Lyon"]),
    ("answer", "Quel est le budget de l’offsite ?", "Team offsite.eml", ["4,500|4 500|4500"]),
    ("answer", "Who will present the Q1 roadmap?", "Team offsite.eml", ["Daniel"]),
    ("answer", "À qui envoyer ses contraintes alimentaires pour l’offsite ?", "Team offsite.eml", ["Tom"]),
    ("answer", "Quelle dose d’amlodipine prend maman ?", "Médicaments maman", ["5 mg"]),
    ("answer", "Quand le cardiologue revoit-il maman ?", "Médicaments maman", ["22 juin"]),
    ("answer", "Which doctor asked for a blood test?", "Médicaments maman", ["Morel"], ["Benali"]),
    ("refusal", "Quel est le numéro de vol pour le retour de Porto ?", None, []),
    ("refusal", "What is the key box code in Porto?", None, []),
    ("refusal", "Quand expire l’assurance de la 308 ?", None, []),
    ("refusal", "Qui assure l’astreinte du week-end en mars ?", None, []),
    ("refusal", "Quelle dose de Lévothyrox prend papa ?", None, []),
    ("refusal", "Who will run the Q2 retrospective?", None, []),
]


QUESTIONS += [
    ("answer", "Combien a coûté la location de la maison en Ardèche ?", "Dépenses vacances été", ["1450"]),
    ("answer", "Qui a payé le restaurant La Treille ?", "Dépenses vacances été", ["Julien"]),
    ("answer", "Combien coûte la pompe à chaleur proposée par Martel ?", "Devis chaudière", ["11 900"]),
    ("answer", "Jusqu’à quand l’offre de Martel est-elle valable ?", "Devis chaudière", ["31 mars"]),
    ("answer", "Quel est le délai d’intervention pour la pompe à chaleur ?", "Devis chaudière", ["trois semaines"]),
    ("answer", "Combien allons-nous payer pour le ravalement ?", "Notes réunion copro", ["2 300"], ["86 000"]),
    ("answer", "Les bornes électriques du parking ont-elles été votées ?", "Notes réunion copro", ["report"]),
    ("answer", "Qui préside le conseil syndical ?", "Notes réunion copro", ["Haddad"], ["Lefort"]),
    ("answer", "Who paid for the canoe trip?", "Dépenses vacances été", ["Sophie"]),
    ("refusal", "Combien a coûté l’hôtel en Ardèche ?", None, []),
    ("refusal", "Quel est le montant de l’aide de l’Anah pour la chaudière ?", None, []),
    ("refusal", "Combien coûtent les bornes électriques du parking ?", None, []),
]


QUESTIONS += [
    ("answer", "À quelle heure arrive l’Eurostar à Londres ?", "London weekend", ["9:30|9 h 30"]),
    ("answer", "Quel est le numéro de réservation de l’hôtel à Londres ?", "London weekend", ["77-KQ-310"]),
    ("answer", "Où sont les cartes Oyster pour Londres ?", "London weekend", ["blue|bleue"]),
    ("answer", "Quel est le code du portail à Rome ?", "Roma viaggio", ["2864"]),
    ("answer", "Quand est la visite des musées du Vatican à Rome ?", "Roma viaggio", ["19"]),
    ("refusal", "Quel est le code du portail à Londres ?", None, []),
    ("refusal", "À quelle heure part le vol retour de Rome ?", None, []),
]


def write(folder: Path):
    corpus = folder / "corpus"
    corpus.mkdir(parents=True, exist_ok=True)
    for name, text in DOCS.items():
        (corpus / name).write_text(text, encoding="utf8")
    with open(folder / "questions.jsonl", "w", encoding="utf8") as out:
        for i, (kind, question, source, values, *forbidden) in enumerate(QUESTIONS, 1):
            row = dict(id=f"D{i:02}", kind=kind, question=question, source=source, values=values, forbidden=forbidden[0] if forbidden else [])
            out.write(json.dumps(row, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    write(Path(sys.argv[1]))
