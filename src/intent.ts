function plain(input: string) {
  return input
    .trim()
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[’']/g, " ")
    .replace(/[-‑–]/g, " ")
    .replace(/\s+/g, " ");
}

export type AssistKind = "summary" | "todo" | "notes" | "advice";

/** Une demande de production (résumé, tâches, notes, conseils), et non une question sur un fait.
 *  Elle commence par l’ordre lui-même : « Paul m’a donné des conseils » reste une note. */
export function assistKind(input: string): AssistKind | null {
  const value = plain(input)
    .replace(/[?.! ]+$/, "")
    .replace(/^(?:(?:est ce que )?(?:tu peux|peux tu|pourrais tu|tu pourrais|pouvez vous) (?:me |nous )?|stp |s il te plait |alors |bon |du coup )+/, "");
  const make = "(?:fais|faire|fait|prepare|preparer|redige|rediger|donne|donner|cree|creer|genere|generer|ecris|dresse|sors)(?: (?:moi|nous))?";
  const tasks = "(?:to ?do(?: list)?|todolist|check ?list|liste (?:de |des )?(?:taches|choses a faire|actions)|plan d actions?)";
  const starts = (pattern: string) => new RegExp("^(?:" + pattern + ")(?!\\w)").test(value);
  if (starts(`${make} (?:(?:une|ma|la|des|mes) )?${tasks}|(?:liste|lister|donne moi) (?:les |mes )?(?:taches|choses a faire|actions)|(?:ma |une )?to ?do(?: list)?$`)
    || /^qu est ce que (?:je dois|j ai a|nous devons|on doit) faire(?: (?:cette semaine|ce mois ci|aujourd hui|demain|bientot|sur .+|pour le projet .+))?$/.test(value))
    return "todo";
  if (starts(`resume(?!(?: )?(?:du|de la|de l|des) .* (?:est|a ete))|resumer|synthetise|synthetiser|${make} (?:(?:un|une|le|la) )?(?:resume|synthese|recap|recapitulatif)|(?:fais|faire)(?: (?:moi|nous))? le point`))
    return "summary";
  if (starts(`${make} (?:(?:des|les|mes|une|un|la|le) )?(?:notes|fiche|compte rendu)`))
    return "notes";
  if (starts(`${make} (?:(?:des|un|tes|vos) )?conseils?|conseille(?: |$)(?:moi|nous)?|que me (?:conseilles|recommandes)(?: tu)?|qu est ce que tu me (?:conseilles|recommandes)|tu me (?:conseilles|recommandes) quoi|aide moi a (?:preparer|organiser|decider|choisir|planifier|anticiper)`))
    return "advice";
  return assistKindEn(value);
}

/** La même chose pour une demande écrite en anglais. « What do I need to do to fix the sink? » reste une question. */
function assistKindEn(input: string): AssistKind | null {
  const value = input.replace(/^(?:(?:can|could|would|will) you (?:please )?|please |hey |ok |so |now )+/, "");
  const make = "(?:make|create|prepare|write|draft|give|generate|draw up|build|put together|do)(?: (?:me|us))?";
  const starts = (pattern: string) => new RegExp("^(?:" + pattern + ")(?!\\w)").test(value);
  const tasks = "(?:to ?do(?: list)?|todo(?: list)?|task list|check ?list|list of (?:tasks|things to do|actions|action items)|action plan)";
  if (starts(`${make} (?:(?:a|an|my|the|our) )?${tasks}|(?:list|show me) (?:my |the |our )?(?:tasks|things to do|action items)|(?:my |a )?to ?do(?: list)?$`)
    || /^what (?:do|should|must) (?:i|we) (?:need to |have to )?do(?: (?:this week|this month|today|tomorrow|next|soon|on .+|for the project .+|about .+))?$/.test(value)
    || /^what (?:have i|do i have|have we|do we have) (?:got )?to do(?: (?:this week|today|tomorrow|soon))?$/.test(value))
    return "todo";
  if (starts(`summari[sz]e|sum up|recap(?! of .* (?:is|was|has) )|brief me on|catch me up on|${make} (?:(?:a|an|the|my) )?(?:summary|recap|rundown|synopsis|overview of)`))
    return "summary";
  if (starts(`write up|${make} (?:(?:some|the|my|a|an) )?(?:notes|meeting notes|minutes|briefing|brief|fact sheet|write ?up)`))
    return "notes";
  if (starts(`${make} (?:(?:some|your|a few) )?(?:advice|tips|recommendations|suggestions)|any (?:advice|tips|recommendations)|i (?:need|would like|d like) (?:some |your )?(?:advice|tips)|what (?:do|would) you (?:advise|recommend|suggest)|advise me|help me (?:prepare|organi[sz]e|decide|choose|plan|get ready)`))
    return "advice";
  return null;
}

/** Un long récit qui finit par « ? » reste une note : une note prise pour une question est perdue,
 *  l’inverse se rattrape. Long : au moins trois phrases, ou plus de quarante mots. */
function isLongStory(value: string): boolean {
  const sentences = value.split(/[.!?？…]+(?:\s|$)/).filter((s) => s.trim());
  if (sentences.length < 3 && value.split(" ").length <= 40) return false;
  // Que des questions : ce n’est pas un récit.
  if (sentences.length >= 3 && /^(?:[^.!?？…]*[?？]\s*)+$/.test(value)) return false;
  // Une longue question qui commence comme une question et tient en deux phrases le reste.
  const opening = sentences[0].replace(/^(?:(?:alors|bon|du coup|dis|et|donc|euh|ok|salut|so|well|hey|um|and|anyway)\b[ ,]*)+/, "");
  return !(sentences.length <= 2 && asks(opening));
}

export function looksLikeQuestion(input: string): boolean {
  const value = plain(input);
  if (/^(?:note (?:que|bien que)|note pour moi|a retenir|pense bete)\b/.test(value)) return false;
  if (/^(?:note (?:that|to self)|remember that|to remember|reminder|memo)\b/.test(value)) return false;
  if (isLongStory(value)) return false;
  if (/[?？]\s*$/.test(value)) return true;
  if (/^(?:quand|lorsque)\b[^,]+,\s*(?:je|j |nous|on|il|elle|le|la)\b/.test(value)) return false;
  if (/^(?:when|while|once|after)\b[^,]+,\s*(?:i|we|you|he|she|they|the|it)\b/.test(value)) return false;
  if (/\b(?:c est pour quand|c est combien|ca coute combien|est prevue? pour quand|a lieu quand)[.!]*$/.test(value)) return true;
  return asks(value);
}

/** La phrase commence comme une question. */
function asks(value: string): boolean {
  return (
    /^(?:qui|quoi|quels?|quelles?|quand|combien|ou|comment|pourquoi|est ce|qu est ce|c est (?:quoi|qui|quand|ou|combien)|on en est ou|ca (?:marche|fonctionne) comment|il y a combien|a quoi|a qui|de quoi|dans quel(?:le)?|pour quel(?:le)?)\b/.test(
      value,
    ) ||
    /^(?:peux tu|pourrais tu|pouvez vous|savez vous|sais tu|dois je|ai je|avons nous|a t (?:il|elle|on)|y a t il|est (?:il|elle)|faut il|as tu|avez vous|serait il)\b/.test(
      value,
    ) ||
    /^(?:tu (?:peux|pourrais) (?:me |nous )?(?:rappeler|dire|retrouver|expliquer|montrer)|rappelle moi|dis moi|retrouve moi|j aimerais savoir|je (?:voudrais|veux) savoir|je me demande)\b/.test(
      value,
    ) ||
    asksEn(value)
  );
}

/** Une phrase anglaise qui commence comme une question. « Will called » (un prénom) n'en est pas une. */
function asksEn(value: string): boolean {
  return (
    /^(?:who|whom|whose|what|when|where|why|how|which)\b/.test(value) ||
    // « Did Paul… », « Is Lise… » : un nom peut suivre ; « Do the dishes » ou « Will called » restent des notes.
    /^(?:is|are|was|were|did|does)\s+\S+\s+\S+/.test(value) ||
    /^(?:is|are|was|were|do|does|did|can|could|should|would|will|have|has|had|am|shall|may|might|must|isn t|aren t|wasn t|didn t|doesn t|don t|haven t|hasn t)\s+(?:i|you|we|they|he|she|it|there|the|a|an|my|our|your|his|her|their|this|that|these|those|anyone|someone|anything|something|anybody|somebody)\b/.test(
      value,
    ) ||
    /^(?:(?:can|could|would) you (?:please )?(?:tell|remind|find|show|explain|look up|check)|tell me|remind me (?!to\b)|find me|i d like to know|i would like to know|i want to know|i wonder|i m wondering|do you know|any idea)\b/.test(
      value,
    )
  );
}

/** Une demande de visuel : on compare, ou on réclame un tableau, une chronologie ou un graphique.
 *  « Que dit le tableau des stocks ? » parle d'un document et reste une question. */
export function visualKind(text: string): "table" | "timeline" | "bars" | null {
  const t = text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[-’']/g, " ").trim();
  const asked = /^(?:peux tu |tu peux |pourrais tu )?(?:me |moi )?(?:fais|faire|montre|montrer|affiche|afficher|donne|donner|prepare|preparer|dresse|trace|compare|comparer|mets|mettre|presente)\b/;
  if (t.length > 200) return null;
  if (!(asked.test(t) || /^(?:comparaison|chronologie|frise|graphique|tableau comparatif)\b/.test(t))) return visualKindEn(t);
  if (/\b(?:chronologie|frise|ordre chronologique|dans l ordre des dates)\b/.test(t)) return "timeline";
  if (/\b(?:graphique|diagramme|histogramme|en barres)\b/.test(t)) return "bars";
  if (/^(?:peux tu |tu peux |pourrais tu )?(?:me |moi )?(?:compare|comparer|comparaison)\b/.test(t) || /\b(?:un|en|sous forme de) tableau\b|\btableau (?:comparatif|recapitulatif)\b|^tableau comparatif\b/.test(t)) return "table";
  return visualKindEn(t);
}

/** En anglais : « What does the stock table say? » parle d'un document et reste une question. */
function visualKindEn(t: string): "table" | "timeline" | "bars" | null {
  const polite = "(?:(?:can|could|would) you (?:please )?|please )?";
  const asked = new RegExp(`^${polite}(?:make|show|display|give|prepare|draw|plot|compare|put|present|create|build|lay out|chart)\\b`);
  if (!(asked.test(t) || /^(?:comparison|timeline|chronology|bar chart|chart of|comparison table|table comparing)\b/.test(t))) return null;
  if (/\b(?:timeline|chronology|chronological order|in date order|by date)\b/.test(t)) return "timeline";
  if (/\b(?:chart|bar chart|bar graph|bars|histogram|plot)\b/.test(t) || new RegExp(`^${polite}plot\\b`).test(t)) return "bars";
  if (new RegExp(`^${polite}(?:compare|comparison)\\b`).test(t) || /\b(?:a|in a|as a|into a) table\b|\b(?:comparison|summary) table\b|^table comparing\b/.test(t)) return "table";
  return null;
}
