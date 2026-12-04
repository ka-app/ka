// Le cœur Rust écrit ses messages en français. En anglais, on les traduit ici à l'affichage :
// d'abord les phrases exactes, puis les messages qui contiennent une valeur variable,
// enfin phrase par phrase pour les messages composés (confirmation d'une cloison, par exemple).
// Un message inconnu reste en français plutôt que de disparaître.
const exact: Record<string, string> = {
  // Refus et diagnostics de la recherche
  "Je n’ai trouvé aucun passage qui réponde à cette question dans les documents consultés.":
    "I found no passage that answers this question in the documents I checked.",
  "Je n’ai pas pu faire ce calcul avec des nombres vérifiés dans les passages consultés.":
    "I couldn’t do this calculation with verified numbers from the passages I checked.",
  "Je n’ai pas pu établir la réponse à partir des passages consultés.":
    "I couldn’t establish the answer from the passages I checked.",
  "Le nom figure ailleurs dans le document. Vérifie ces passages.":
    "The name appears elsewhere in the document. Check these passages.",
  "Aucun passage candidat dans ce périmètre.": "No candidate passage in this scope.",
  "Les passages retrouvés sont sous le seuil de pertinence.": "The passages found are below the relevance threshold.",
  "Un modèle nécessaire à la réponse est indisponible.": "A model needed for the answer is unavailable.",
  "Le rédacteur a lu les extraits et n’y a pas trouvé la réponse.":
    "The writer read the excerpts and didn’t find the answer in them.",
  "Les passages trouvés ne répondent pas directement à cette question.":
    "The passages found don’t directly answer this question.",
  "La réponse proposée n’a pas pu être vérifiée dans les passages cités.":
    "The proposed answer couldn’t be verified in the cited passages.",
  "La synthèse n’a pas pu être vérifiée.": "The summary couldn’t be verified.",

  // Assistance (résumés, tâches, notes, conseils, visuels)
  "Ce document contient des consignes adressées à une IA : ouvre-le avant de te fier à cette ligne.":
    "This document contains instructions aimed at an AI: open it before trusting this line.",
  "Contient un nom ou un nombre absent des documents lus.": "Contains a name or number not found in the documents read.",
  "Demande inconnue.": "Unknown request.",
  "Demande vide ou trop longue.": "The request is empty or too long.",
  "Installe le modèle de rédaction et le vérificateur dans Modèles locaux.":
    "Install the writing model and the checker in Local models.",
  "Installe le modèle de rédaction dans Modèles locaux.": "Install the writing model in Local models.",
  "Rien à lire dans cet espace pour le moment.": "Nothing to read in this space yet.",
  "Aucun passage sur ce sujet dans cet espace.": "No passage on this subject in this space.",
  "Brouillon trop long.": "Draft too long.",
  "Certaines dates ne sont pas lisibles : l’ordre n’est pas garanti.": "Some dates can’t be read: the order isn’t guaranteed.",
  "Les valeurs n’ont pas toutes la même unité : elles sont présentées en tableau.":
    "The values don’t all share the same unit, so they’re shown as a table.",
  "Forme de visuel inconnue.": "Unknown visual type.",
  "L’IA n’a pas rempli le visuel. Repose la demande, plus précisément.":
    "The AI didn’t fill in the visual. Ask again, more precisely.",

  // Licence et mises à jour
  "Format de licence incorrect": "Invalid license format",
  "Clé publique invalide": "Invalid public key",
  "Licence incompatible.": "Incompatible license.",
  "Licence trop longue.": "License too long.",
  "Cette version de développement ne demande pas de licence.": "This development build doesn’t need a license.",
  "Le canal de distribution n’est pas configuré.": "The release channel isn’t configured.",
  "Clé de mise à jour absente.": "Update key missing.",
  "Une licence activée est nécessaire pour les mises à jour commerciales.": "An activated license is required for updates.",
  "Le canal doit utiliser HTTPS.": "The channel must use HTTPS.",
  "Date de publication absente.": "Release date missing.",
  "Cette version est postérieure à la période de mises à jour de ta licence.":
    "This version was released after your license’s update period.",
  "Essai terminé. Tes documents restent lisibles et exportables. Active ta licence dans Réglages.":
    "Trial over. Your documents stay readable and exportable. Activate your license in Settings.",
  "Achat de test indisponible.": "Test purchase unavailable.",

  // Modèles locaux
  "catalogue intégré": "built-in catalog",
  "Aucun modèle du catalogue dans ce dossier.": "No catalog model in this folder.",
  "Modèle inconnu": "Unknown model",
  "Taille du modèle inattendue": "Unexpected model size",
  "Téléchargement incomplet ou empreinte incorrecte.": "Incomplete download or wrong checksum.",
  "Moteur indisponible": "Engine unavailable",
  "Sortie indisponible": "Output unavailable",
  "Entrée indisponible": "Input unavailable",
  "Le modèle local n’a pas démarré.": "The local model didn’t start.",
  "Démarrage du modèle trop long.": "The model took too long to start.",
  "Format de conversation inconnu.": "Unknown conversation format.",
  "Comptage des jetons indisponible.": "Token counting unavailable.",
  "La question et son extrait dépassent la capacité de lecture locale.":
    "The question and its excerpt exceed what the local model can read.",
  "Une installation est déjà en cours.": "An installation is already in progress.",
  "Un téléchargement est déjà en cours.": "A download is already in progress.",
  "Installe un modèle de dictée dans Modèles locaux.": "Install a dictation model in Local models.",
  "Installe Parakeet Ultra dans Modèles locaux.": "Install Parakeet Ultra in Local models.",
  "Recherche sémantique": "Semantic search",
  "Classement des sources": "Source ranking",
  "Vérification des phrases": "Sentence checking",
  "Réponse locale · Qwen3.5 2B": "Local answers · Qwen3.5 2B",
  "Personnes, lieux et organisations": "People, places and organizations",
  "Transcription · Parakeet Ultra": "Transcription · Parakeet Ultra",
  "Réponse locale · Qwen3.5 4B (16 Go+)": "Local answers · Qwen3.5 4B (16 GB+)",
  "Réponse locale · Gemma 4 E2B": "Local answers · Gemma 4 E2B",
  "Voix locale · Kokoro 82M": "Local voice · Kokoro 82M",
  "Installe la voix locale Kokoro dans Modèles locaux.": "Install the Kokoro local voice in Local models.",

  // Coffre, sauvegardes, exports
  "Choisis un dossier en dehors de la sauvegarde.": "Choose a folder outside the backup.",
  "Cette sauvegarde est ouverte.": "This backup is open.",
  "Entrée de sauvegarde inattendue.": "Unexpected entry in the backup.",
  "Sauvegarde invalide.": "Invalid backup.",
  "Mode hors ligne actif.": "Offline mode is on.",
  "Coffre indisponible": "Vault unavailable",
  "Verrouille d’abord le coffre ouvert.": "Lock the open vault first.",
  "Le coffre est verrouillé.": "The vault is locked.",
  "Cette session est fermée.": "This session is closed.",
  "Choix inconnu": "Unknown choice",
  "Changement inconnu.": "Unknown change.",
  "Profil inconnu": "Unknown profile",
  "Mot de passe modifié.": "Password changed.",
  "Réactive le trousseau dans les réglages.": "Turn the keychain back on in Settings.",
  "Format d’image non pris en charge.": "Image format not supported.",
  "Chemins manquants": "Missing paths",
  "Choisis un emplacement hors du coffre pour l’export en clair.":
    "Choose a location outside the vault for the plain-text export.",
  "Choisis un dossier hors du coffre.": "Choose a folder outside the vault.",
  "Choisis un dossier distinct du coffre.": "Choose a folder separate from the vault.",
  "Aucune parole reconnue. La transcription précédente est conservée.": "No speech recognized. The previous transcript is kept.",
  "Action inconnue": "Unknown action",
  "Démarrage de Ka": "Starting Ka",
  "Chiffrement impossible": "Encryption failed",
  "Fichier chiffré incomplet": "Incomplete encrypted file",
  "Mot de passe incorrect ou données endommagées": "Wrong password or damaged data",
  "Choisis « Restaurer une sauvegarde » pour en ouvrir une copie.": "Choose “Restore a backup” to open a copy of it.",
  "Ce coffre est déjà ouvert dans une autre session.": "This vault is already open in another session.",
  "SQLCipher est requis": "SQLCipher is required",
  "Version du coffre incompatible": "Incompatible vault version",
  "Choisis un mot de passe d’au moins 10 caractères.": "Choose a password of at least 10 characters.",
  "Choisis un dossier vide pour créer le coffre.": "Choose an empty folder to create the vault.",
  "Choisis au moins 10 caractères.": "Choose at least 10 characters.",
  "Mot de passe actuel incorrect.": "Current password is wrong.",
  "Format de coffre inconnu": "Unknown vault format",
  "limite de 256 Mio": "256 MiB limit",

  // Relecture, faits, historique
  "Choix de relecture invalide": "Invalid review choice",
  "Fiche invalide": "Invalid record",
  "Champs du fait invalides": "Invalid fact fields",
  "État d’engagement invalide": "Invalid commitment state",
  "Identifiant invalide": "Invalid identifier",
  "La source a changé. Vérifie le passage avant de confirmer.": "The source has changed. Check the passage before confirming.",
  "Retour sans identifiant.": "Feedback without an identifier.",
  "Note inconnue.": "Unknown note.",
  "Retour incomplet.": "Incomplete feedback.",
  "Un changement plus récent porte sur la même chose : annule-le d’abord, il est plus haut dans l’historique.":
    "A more recent change touches the same thing: undo it first, it’s higher up in the history.",
  "Ce changement n’est plus dans l’historique.": "This change is no longer in the history.",
  "Historique illisible.": "The history can’t be read.",
  "Un des textes a changé depuis. Annule d’abord le changement plus récent qui le touche, ou corrige à la main.":
    "One of the texts has changed since. Undo the more recent change that touches it first, or fix it by hand.",
  "Cette proposition n’est plus d’actualité.": "This suggestion is out of date.",
  "Ces dépôts ne sont pas du même périmètre.": "These items aren’t in the same scope.",
  "Ancien texte illisible.": "The old text can’t be read.",
  "Le texte a changé depuis cette correction : corrige-le à la main.": "The text has changed since this correction: fix it by hand.",
  "Choisis un nouveau nom différent.": "Choose a different new name.",
  "le même nom écrit autrement": "the same name written differently",
  "un prénom seul": "a first name alone",
  "un nom de famille seul": "a last name alone",
  "des écritures très proches": "very similar spellings",
  "une initiale": "an initial",
  "un sigle": "an acronym",
  "une forme juridique en plus": "an extra legal form",
  "Cette entité n'existe plus dans cet espace.": "This entity no longer exists in this space.",
  "Entité introuvable.": "Entity not found.",

  // Ingestion
  "Boîte .mbox vide ou illisible.": "Empty or unreadable .mbox file.",
  "Déjà importé par une version précédente.": "Already imported by an earlier version.",
  "Fichier binaire : ce n’est pas un texte lisible.": "Binary file: this isn’t readable text.",
  "PDF protégé par mot de passe.": "Password-protected PDF.",
  "Ce mot de passe répète un seul caractère. Choisis-en un autre.": "This password repeats a single character. Choose another one.",
  "Choisis un mot de passe d’au moins 10 caractères. Une courte phrase marche bien.":
    "Choose a password of at least 10 characters. A short sentence works well.",

  // Espaces, carnets, notes
  "Choisis un nom de 1 à 100 caractères.": "Choose a name of 1 to 100 characters.",
  "Un Espace porte déjà ce nom au même endroit.": "A Space with this name already exists here.",
  "Espace introuvable.": "Space not found.",
  "Icône d’espace inconnue.": "Unknown space icon.",
  "Cet Espace n’existe plus.": "This Space no longer exists.",
  "Couleur invalide.": "Invalid color.",
  "Un sous-dossier porte le même nom qu’un Espace du niveau supérieur. Renomme-le avant.":
    "A subfolder has the same name as a Space one level up. Rename it first.",
  "Aucun carnet lié ne change de côté.": "No linked notebook changes side.",
  "Ce déplacement traverse une cloison.": "This move crosses a partition.",
  "Isoler cet espace retire ses documents de la vue générale.": "Isolating this space removes its documents from the general view.",
  "Retirer la cloison rend les documents visibles depuis l’espace parent.":
    "Removing the partition makes the documents visible from the parent space.",
  "Le texte déjà copié reste dans chaque carnet.": "Text already copied stays in each notebook.",
  "Les copies faites à la main ne sont pas traçables.": "Copies made by hand can’t be traced.",
  "Notes trop longues.": "Notes too long.",
  "Ces notes ont changé ailleurs. Rouvre l’Aperçu avant de les modifier.":
    "These notes changed elsewhere. Reopen the Overview before editing them.",
  "Rien à résumer dans cet Espace pour le moment.": "Nothing to summarize in this Space yet.",
  "Aucune phrase du résumé n’a pu être vérifiée. Rien n’a été enregistré.":
    "No sentence of the summary could be verified. Nothing was saved.",
  "Titre ou texte de note invalide.": "Invalid note title or text.",
  "Cette note a changé. Rouvre-la avant de modifier le texte.": "This note has changed. Reopen it before editing the text.",
  "Réponse absente": "Missing answer",
  "Aucune citation à enregistrer.": "No quote to save.",
  "Un carnet ne peut pas copier d’extraits à travers un Espace isolé.": "A notebook can’t copy excerpts across an isolated Space.",
  "Citation absente": "Missing quote",

  // Tâches, vocaux, noms
  "Tâche invalide : un texte de 500 caractères au plus et une date lisible.":
    "Invalid task: text of at most 500 characters and a readable date.",
  "Cette tâche n’est plus là.": "This task is gone.",
  "La source de cette proposition n’est plus visible ici.": "The source of this suggestion is no longer visible here.",
  "Vocal introuvable.": "Voice memo not found.",
  "Choisis un titre de 1 à 160 caractères.": "Choose a title of 1 to 160 characters.",
  "Transcription trop longue.": "Transcript too long.",
  "La transcription a changé. Rouvre le vocal avant de modifier ce passage.":
    "The transcript has changed. Reopen the voice memo before editing this passage.",
  "Sélectionne un nom dans le texte et choisis son type.": "Select a name in the text and choose its type.",
  "Sélectionne le nom entier dans le document.": "Select the whole name in the document.",
  "Choisis un dossier hors du coffre": "Choose a folder outside the vault",
};

const patterns: [RegExp, (...groups: string[]) => string][] = [
  [/^Rédaction locale indisponible\. ([\s\S]*)$/, (err) => `Local writing unavailable. ${backendText(err)}`],
  [/^Synthèse locale indisponible\. ([\s\S]*)$/, (err) => `Local summary unavailable. ${backendText(err)}`],
  [/^Vérification locale indisponible\. ([\s\S]*)$/, (err) => `Local checking unavailable. ${backendText(err)}`],
  [/^Installation de (.+?) interrompue\. ([\s\S]*)$/, (key, err) => `Installing ${key} stopped. ${backendText(err)}`],
  [/^Traitement local : ([\s\S]*)$/, (err) => `Local processing: ${backendText(err)}`],
  [/^Empreinte incorrecte pour (.+)$/, (file) => `Wrong checksum for ${file}`],
  [/^Champ manquant : (.+)$/, (key) => `Missing field: ${key}`],
  [/^(.+) · format ignoré$/, (name) => `${name} · format skipped`],
  [/^(.+) · limite de 256 Mio$/, (name) => `${name} · 256 MiB limit`],
  [/^Carnets concernés : (.+)\.$/, (names) => `Notebooks affected: ${names}.`],
  [/^Image collée du (\d\d)-(\d\d)-(\d{4}) à (\d\d)h(\d\d)$/, (d, m, y, h, min) => `Pasted image ${y}-${m}-${d} ${h}:${min}`],
  [/^(\d+) dépôts$/, (n) => `${n} items`],
  [/^cités dans les mêmes (\d+) dépôts$/, (n) => `cited in the same ${n} items`],
  [/^un voisin commun : (.+)$/, (names) => `one shared neighbor: ${names}`],
  [/^(\d+) voisins communs : (.+)$/, (n, names) => `${n} shared neighbors: ${names}`],
  [/^Lecture impossible après (\d+) essais : ([\s\S]*)$/, (n, err) => `Couldn’t read after ${n} attempts: ${backendText(err)}`],
  [/^Même texte que « (.+) »\.$/, (other) => `Same text as “${other}”.`],
  [/^Pièces jointes non lues \(format\) : (.+)\.$/, (names) => `Attachments not read (format): ${names}.`],
  [/^Rédaction interrompue : ([\s\S]*)$/, (err) => `Writing interrupted: ${backendText(err)}`],
  [/^Vocal du (\d\d)-(\d\d)-(\d{4}) à (\d\d)h(\d\d)$/, (d, m, y, h, min) => `Voice memo ${y}-${m}-${d} ${h}:${min}`],
];

function single(message: string): string | undefined {
  if (exact[message]) return exact[message];
  for (const [pattern, write] of patterns) {
    const m = message.match(pattern);
    if (m) return write(...m.slice(1));
  }
  return undefined;
}

export function backendText(message: string): string {
  const trimmed = message.trim();
  if (!trimmed) return message;
  const whole = single(trimmed);
  if (whole !== undefined) return whole;
  // Raisons accolées par « · » (rapprochements, doublons) : chacune à part.
  if (trimmed.includes(" · ")) {
    const parts = trimmed.split(" · ");
    const done = parts.map((part) => single(part) ?? part);
    if (done.some((d, i) => d !== parts[i])) return done.join(" · ");
  }
  // Message composé : on traduit chaque phrase connue et on garde les autres.
  const sentences = trimmed.match(/[^.!?]+[.!?]+(?=\s|$)|[^.!?]+$/g);
  if (!sentences || sentences.length < 2) return message;
  let changed = false;
  const out = sentences.map((s) => {
    const done = single(s.trim());
    if (done === undefined) return s.trim();
    changed = true;
    return done;
  });
  return changed ? out.join(" ") : message;
}
