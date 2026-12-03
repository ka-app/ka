// Fiche d'un document et éditeur de note.
import { section } from "./types";

export const source = section({
  en: {
    label: "Source document",
    close: "Close the source",
    opening: "Opening the document…",
    models: "Models",
    pages: "Pages",
    previous: "Previous",
    next: "Next",
    pageOf: "Page {page} / {pages}",
    editedTranscript: "Corrected transcript · audio position unknown",
    citedSegment: "Cited passage · located by segment",
  },
  fr: {
    label: "Document source",
    close: "Fermer la source",
    opening: "Ouverture du document…",
    models: "Modèles",
    pages: "Pages",
    previous: "Précédente",
    next: "Suivante",
    pageOf: "Page {page} / {pages}",
    editedTranscript: "Transcription corrigée · position audio inconnue",
    citedSegment: "Passage cité · repérage par segment",
  },
});

export const note = section({
  en: {
    title: "Title",
    body: "Note text",
    edit: "Edit the note",
    exportMarkdown: "Export as Markdown",
    recheckTitle: "Source to check again: passage changed, deleted or in another isolated space",
    recheck: "to check again",
  },
  fr: {
    title: "Titre",
    body: "Texte de la note",
    edit: "Modifier la note",
    exportMarkdown: "Exporter en Markdown",
    recheckTitle: "Source à revérifier : passage modifié, supprimé ou dans un autre espace isolé",
    recheck: "à revérifier",
  },
});

export const voice = section({
  en: {
    title: "Voice memo title",
    confirm: "Confirm",
    rename: "Rename the voice memo",
    transcript: "Transcript",
    fullTranscript: "Full transcript",
    chipLabel: "{text} · {type} · Change the type",
    none: "No transcript.",
    typePlaceholder: "Type what you said…",
    hintEditing: "Enter to save · Shift + Enter for a new line",
    hintReading: "Double-click to correct · Select a name to tag it",
    closeType: "Close the type picker",
    tagSelection: "Tag the selection",
    suggestedTitle: "Suggested title",
    renameTo: "Rename to {name}",
    retranscribe: "Transcribe this voice memo again",
    askIt: "Ask the question from the voice memo",
    retryWarning: "A new transcript will replace your corrections if speech is detected.",
    retryConfirm: "Transcribe again",
    keepFixes: "Keep my corrections",
  },
  fr: {
    title: "Titre du vocal",
    confirm: "Valider",
    rename: "Renommer le vocal",
    transcript: "Transcription",
    fullTranscript: "Transcription complète",
    chipLabel: "{text} · {type} · Modifier le type",
    none: "Aucune transcription.",
    typePlaceholder: "Saisis ce que tu as dit…",
    hintEditing: "Entrée pour enregistrer · Maj + Entrée pour une nouvelle ligne",
    hintReading: "Double-clic pour corriger · Sélectionne un nom pour le classer",
    closeType: "Fermer le choix du type",
    tagSelection: "Classer la sélection",
    suggestedTitle: "Titre suggéré",
    renameTo: "Renommer en {name}",
    retranscribe: "Retranscrire ce vocal",
    askIt: "Poser la question du vocal",
    retryWarning: "Une nouvelle transcription remplacera tes corrections si de la parole est détectée.",
    retryConfirm: "Relancer la transcription",
    keepFixes: "Garder mes corrections",
  },
});

export const visual = section({
  en: {
    eyeline: "Visual · {where}",
    shape: "Visual shape",
    source: "Source",
    openSourceOf: "Open the source of {label}",
    missing: "No value in the passages read: {list}.",
    nothing: "No row was found as-is in the sources: nothing is drawn.",
    rejected: (p) =>
      `${p.n} row${p.n === 1 ? "" : "s"} set aside: Ka didn't find this name with this value`,
    prepared: (p) =>
      `Prepared by the local AI from ${p.passages} passage${p.passages === 1 ? "" : "s"} of ${p.documents} item${p.documents === 1 ? "" : "s"}`,
    outOf: " out of {n} available passages",
    checkScope:
      "Ka checks that the name and the value appear together in the source, not that nothing is missing: open it if it matters.",
  },
  fr: {
    eyeline: "Visuel · {where}",
    shape: "Forme du visuel",
    source: "Source",
    openSourceOf: "Ouvrir la source de {label}",
    missing: "Sans valeur dans les passages lus : {list}.",
    nothing: "Aucune ligne n’a été retrouvée telle quelle dans les sources : rien n’est dessiné.",
    rejected: (p) =>
      `${p.n} ligne${Number(p.n) > 1 ? "s" : ""} écartée${Number(p.n) > 1 ? "s" : ""} : Ka n’a pas retrouvé ce nom avec cette valeur`,
    prepared: "Préparé par l’IA locale à partir de {passages} passage(s) de {documents} dépôt(s)",
    outOf: " sur {n} passages disponibles",
    checkScope:
      "Ka vérifie que le nom et la valeur figurent ensemble dans la source, pas que rien ne manque : ouvre-la si c’est important.",
  },
});
