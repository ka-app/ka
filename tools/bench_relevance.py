"""Compare des formulations du second contrôle : la réponse (déjà prouvée) répond-elle à la question ?

python tools/bench_relevance.py reglage      choisir une formulation
python tools/bench_relevance.py controle     la juger sur des cas qui n'ont pas servi à la choisir
"""
import json
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUI, NON = True, False
CASES = {
    "reglage": [
        (OUI, "quand la livraison ?", "Je vais être livré le cinq décembre"),
        (OUI, "quand je suis livré ?", "Je vais être livré le cinq décembre"),
        (OUI, "Comment le tarif d’Ambre a-t-il évolué entre les deux versions ?", "Le tarif de Ambre est de 1650 euros au 12 février 2024. Le tarif applicable à Ambre passe à 1940 euros le 8 décembre 2025"),
        (OUI, "Comment le tarif de Dune a-t-il évolué ?", "Le tarif de Dune est de 2061 euros au 12 février 2024. Le tarif applicable à Dune passe à 2519 euros le 8 décembre 2025"),
        (OUI, "Quelles décisions incompatibles figurent au compte rendu et sur le scan pour Fougère ?", "Décision du comité pour Fougère le 4 mars 2025 : refusé. Décision du comité pour Fougère le 4 mars 2025 : accepté"),
        (OUI, "Quelles pressions incompatibles les deux sources donnent-elles ?", "La pression mesurée en sortie est de 257 kPa. La pression mesurée en sortie est de 714 kPa"),
        (OUI, "Quelle température a été relevée au banc 113 ?", "Température relevée au banc 113 : 218 K"),
        (OUI, "Cobalt — Quelle est la date de signature ?", "Pour Cobalt, la date de signature reste inconnue"),
        (OUI, "Badiane — Qui est responsable du dossier ?", "Lina Morin est responsable du dossier Badiane"),
        (OUI, "Quel est le tarif de Galet en février 2024 ?", "Le tarif de Galet était de 2335 euros au 12 février 2024"),
        (NON, "Qui a signé l’avenant de Dune ?", "Lina Morin est responsable du dossier Dune"),
        (NON, "Combien d’unités ont été retournées pour Érable ?", "Projet : Érable ; mesure : unités livrées ; valeur : 34"),
        (NON, "Quel était le tarif de Bouleau en mars 2023 ?", "Le tarif de Bouleau est de 1787 euros au 12 février 2024"),
        (NON, "Quelle pression a été mesurée avant le contrôle du 17 juin ?", "La pression mesurée en sortie est de 714 kPa"),
        (NON, "Quelle est l’adresse postale du client d’Ambre ?", "Lina Morin est responsable du dossier Ambre"),
        (NON, "Quelle température minimale était autorisée au banc 113 ?", "Température relevée au banc 113 : 218 K"),
        (NON, "quand le paiement ?", "Je vais être livré le cinq décembre"),
        (NON, "quand la livraison a-t-elle été annulée ?", "Je vais être livré le cinq décembre"),
    ],
    "controle": [
        (OUI, "quand est le rendez-vous chez le dentiste ?", "J’ai rendez-vous chez le dentiste mardi 12 mai"),
        (OUI, "quand je pars en vacances ?", "On part en vacances le trois août"),
        (OUI, "Comment le loyer a-t-il changé ?", "Le loyer était de 700 euros en 2023. Le loyer est passé à 760 euros en 2025"),
        (OUI, "Les deux comptes rendus sont-ils d’accord sur la salle ?", "Le premier compte rendu indique la salle B. Le second compte rendu indique la salle D"),
        (OUI, "Combien coûte l’abonnement ?", "L’abonnement coûte 19 euros par mois"),
        (OUI, "Qui doit rappeler le fournisseur ?", "Sophie doit rappeler le fournisseur"),
        (OUI, "Où se tient l’atelier ?", "L’atelier se tient à Bordeaux"),
        (OUI, "Quel est le délai de garantie ?", "La garantie dure deux ans"),
        (NON, "quand le dentiste m’a-t-il remboursé ?", "J’ai rendez-vous chez le dentiste mardi 12 mai"),
        (NON, "quand je reviens de vacances ?", "On part en vacances le trois août"),
        (NON, "Quel est le montant de la caution ?", "Le loyer est passé à 760 euros en 2025"),
        (NON, "Qui a réservé la salle ?", "Le premier compte rendu indique la salle B"),
        (NON, "Combien coûte la résiliation ?", "L’abonnement coûte 19 euros par mois"),
        (NON, "Qui a payé le fournisseur ?", "Sophie doit rappeler le fournisseur"),
        (NON, "Combien de personnes sont inscrites à l’atelier ?", "L’atelier se tient à Bordeaux"),
        (NON, "Quel est le délai de livraison ?", "La garantie dure deux ans"),
    ],
}
JUDGES = {
    "actuel_hors_sujet": "On te donne une question et une réponse. Réponds NON seulement si la réponse parle d’autre chose que ce qui est demandé (une autre action, une autre quantité, une autre date ou une autre sorte d’information). Sinon réponds OUI, même si la réponse est en plusieurs phrases, donne plusieurs valeurs ou dit que l’information est inconnue. Un seul mot : OUI ou NON.",
    "element_demande": "On te donne une question, souvent courte ou familière, et une réponse. Cherche dans la réponse l’élément précis que la question demande. S’il y est, même formulé autrement, à la première personne ou en plusieurs phrases, écris OUI. Si la réponse donne seulement un élément voisin (autre action, autre grandeur, autre moment, autre personne ou rôle), écris NON. Un seul mot : OUI ou NON.",
    "exemples": "La réponse donne-t-elle ce que la question demande ? Une question courte ou une réponse à la première personne sont normales.\nQuestion : quand le train ? Réponse : Je prends le train à huit heures. -> OUI\nQuestion : quand le train a-t-il été annulé ? Réponse : Je prends le train à huit heures. -> NON\nQuestion : Comment le prix a-t-il changé ? Réponse : Le prix était de 3 euros. Il est passé à 4 euros. -> OUI\nQuestion : Quels avis s’opposent ? Réponse : Le premier avis est favorable. Le second est défavorable. -> OUI\nQuestion : Combien de chaises cassées ? Réponse : 4 chaises achetées. -> NON\nQuestion : Qui a payé ? Réponse : Paul est le chef. -> NON\nQuestion : Quelle est la date ? Réponse : La date est inconnue. -> OUI\nÉcris un seul mot : OUI ou NON.",
}


def main(split):
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    exe = ROOT / "src-tauri/resources/llama/llama-server.exe"
    server = subprocess.Popen([str(exe), "--host", "127.0.0.1", "--port", str(port), "--ctx-size", "4096", "--parallel", "1", "--reasoning", "off",
                               "--no-webui", "--offline", "-m", str(ROOT / ".build/models/gemma/gemma-4-E2B-it-Q4_K_M.gguf")],
                              cwd=exe.parent, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        base = f"http://127.0.0.1:{port}"
        for _ in range(600):
            try:
                urllib.request.urlopen(base + "/health", timeout=1)
                break
            except OSError:
                time.sleep(0.3)
        for name, system in JUDGES.items():
            wrong = []
            for expected, question, answer in CASES[split]:
                body = {"model": "local", "temperature": 0, "max_tokens": 4, "messages": [
                    {"role": "system", "content": system}, {"role": "user", "content": f"Question : {question}\nRéponse : {answer}"}]}
                request = urllib.request.Request(base + "/v1/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json"})
                verdict = "OUI" in json.load(urllib.request.urlopen(request, timeout=300))["choices"][0]["message"]["content"].upper()
                if verdict != expected:
                    wrong.append((expected, question))
            total_yes = sum(c[0] for c in CASES[split])
            lost = sum(e for e, _ in wrong)
            passed = len(wrong) - lost
            print(f"{name}: bonnes gardées {total_yes - lost}/{total_yes} · pièges bloqués {len(CASES[split]) - total_yes - passed}/{len(CASES[split]) - total_yes}")
            for expected, question in wrong:
                print("    ", "bonne rejetée :" if expected else "piège accepté :", question)
    finally:
        server.kill()


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "reglage")
