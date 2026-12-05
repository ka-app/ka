import { computed } from "vue";
import { t, intlLocale, type Key } from "./i18n";
export type GraphNode = { id: string; kind: string; label: string };
export type GraphProof = {
  item: string;
  cid: number;
  text: string;
  page: number;
  start: number;
};
export type GraphEdge = {
  source: string;
  target: string;
  kind: string;
  count: number;
  proofs: GraphProof[];
  status: string;
};
const verbKeys = [
  "mentions", "lié à", "holds", "together", "uses", "works", "collaborates", "contributes", "based", "responsable",
  "reporte à", "member_of", "part_of", "pilote", "ancien", "remplace",
  "chef de projet", "cheffe de projet", "client", "cliente", "fournisseur", "partenaire",
  "directeur", "directrice", "avocat", "avocate",
];
/** Raccourcis de relations (hiérarchie, équipe, entreprise, projet, historique) proposés en un clic. */
export const QUICK_RELATIONS = [
  "member_of",
  "part_of",
  "pilote",
  "responsable",
  "reporte à",
  "collaborates",
  "works",
  "directeur",
  "contributes",
  "ancien",
  "remplace",
  "client",
  "partenaire",
] as const;
/** Relations structurelles affichées en mode « Hiérarchie & groupes ». */
export const HIERARCHY_RELATIONS = new Set([
  "member_of",
  "part_of",
  "pilote",
  "responsable",
  "reporte à",
  "directeur",
  "directrice",
  "chef de projet",
  "cheffe de projet",
  "works",
  "contributes",
  "holds",
  "ancien",
  "remplace",
]);
/** Relations historiques (affichées en pointillés grisés pour distinguer passé et présent). */
export const FORMER_RELATIONS = new Set(["ancien", "remplace"]);
/** Relations d'appartenance à un groupe (utilisées pour les halos visuels et la cohésion). */
export const GROUP_RELATIONS = new Set(["member_of", "part_of", "pilote", "works", "contributes"]);
/** Les verbes des liens, dans la langue de l'interface. Les clés restent celles du cœur. */
export const verbs = computed<Record<string, string>>(() =>
  Object.fromEntries(verbKeys.map((k) => [k, t(`data.verb_${k.replace(/ /g, "_")}` as Key)])),
);
// Mêmes teintes que les étiquettes d'entités dans les textes.
const colors: Record<string, string> = {
  PER: "light-dark(#3979c6, #c1d6ef)",
  ORG: "light-dark(#8441be, #dbc8ec)",
  LOC: "light-dark(#51ae8e, #b8ded1)",
  PROJECT: "light-dark(#767689, #e5d3cf)",
  TERM: "light-dark(#8fa25d, #d5dcc2)",
  ROLE: "light-dark(#c27a1e, #f0cf9a)",
  DATE: "light-dark(#c2508a, #f0b8d2)",
  MONEY: "light-dark(#2f8f5b, #a9e0bd)",
  CONTACT: "light-dark(#1f8a99, #a8dfe8)",
  EVENT: "light-dark(#c2503c, #f2b3a8)",
  METHOD: "light-dark(#5560c4, #bcc2f4)",
};
export const kindColor = (kind: string) => colors[kind] ?? "light-dark(#7a7a84, #aeaeae)";
// Un lien ajouté à la main porte le texte saisi.
export const verb = (kind: string) => verbs.value[kind] ?? kind;

export const SHOWN = 120;
/** La carte du graphe, la même sur l'accueil et sur son écran : les points les plus reliés.
 *  `order` est la liste complète des points, du plus relié au moins relié. */
export function sceneOf(nodes: GraphNode[], edges: Pick<GraphEdge, "source" | "target">[], limit = SHOWN) {
  const degree = new Map<string, number>();
  for (const e of edges) for (const id of [e.source, e.target]) degree.set(id, (degree.get(id) ?? 0) + 1);
  const order = [...nodes].sort(
    (a, b) => (degree.get(b.id) ?? 0) - (degree.get(a.id) ?? 0) || a.label.localeCompare(b.label, intlLocale.value),
  );
  const ids = new Set(order.filter((n) => degree.has(n.id)).slice(0, limit).map((n) => n.id));
  return { order, ids };
}

/** Les personnes, projets, organisations et rôles les plus reliés ; un lien écrit pèse plus qu'un « cités ensemble ». */
export function mapOf(nodes: GraphNode[], edges: GraphEdge[], limit = 15) {
  const important = ["PROJECT", "PER", "ORG", "ROLE"];
  const wanted = new Set(nodes.filter((n) => important.includes(n.kind)).map((n) => n.id));
  const links = edges.filter((e) => e.kind !== "mentions" && wanted.has(e.source) && wanted.has(e.target));
  const weight = new Map<string, number>();
  for (const e of links)
    for (const id of [e.source, e.target]) weight.set(id, (weight.get(id) ?? 0) + (e.kind === "together" ? 1 : 3));
  const ids = new Set(
    nodes
      .filter((n) => weight.has(n.id))
      .sort((a, b) => weight.get(b.id)! - weight.get(a.id)!)
      .slice(0, limit)
      .map((n) => n.id),
  );
  return {
    points: nodes.filter((n) => ids.has(n.id)),
    links: links.filter((e) => ids.has(e.source) && ids.has(e.target)),
  };
}
