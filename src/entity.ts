// La page d'une entité : ce que renvoie `entity_page`, et la mise en forme qui ne dépend pas de l'écran.
import type { GraphEdge, GraphNode, GraphProof } from "./relations";
import type { Pair } from "./names";

export type EntityNode = GraphNode & { rank: number };
export type Quote = { text: string; cid: number; page: number; start: number };
export type LinkedDocument = { id: string; title: string; kind: string; created: number; count: number; quote: Quote | null };
export type SummaryLine = { text: string; item: string; cid: number; page: number; start: number; title: string | null };
export type Moment = {
  date: string;
  label: string;
  text: string;
  type: "date" | "dépôt";
  sort: number;
  /** Plusieurs dépôts du même jour réunis sur une ligne. */
  titles?: string[];
  source: { item: string; cid: number | null; page?: number; start?: number; title: string; kind: string };
};
export type Relation = {
  source: string;
  target: string;
  kind: string;
  status: string;
  count: number;
  proofs: GraphProof[];
  other: EntityNode;
};
export type Suggestion = {
  source: string;
  target: string;
  kind: string;
  score: number;
  reason: string;
  documents: string[];
  together: boolean;
  sourceNode?: EntityNode;
  targetNode?: EntityNode;
};
export type EntityPage = {
  node: EntityNode;
  aliases: string[];
  documents: LinkedDocument[];
  summary: SummaryLine[];
  timeline: Moment[];
  relations: Relation[];
  neighbors: { nodes: EntityNode[]; edges: GraphEdge[] };
  suggestions: Suggestion[];
  /** Doublons probables : les mêmes paires que dans « À trancher ». */
  duplicates?: Pair[];
};
export type PathStep = { source: string; target: string; kind: string; status: string; proof: GraphProof | null };
export type Path = { found: boolean; nodes?: EntityNode[]; steps: PathStep[] };

/** Les relations qu'on peut choisir en acceptant un rapprochement. */
export const LINK_CHOICES = ["lié à", "member_of", "part_of", "pilote", "responsable", "reporte à", "works", "collaborates", "contributes", "uses", "based", "ancien", "remplace", "client", "partenaire", "fournisseur", "directeur"];

const at = (day: string) => new Date(day + "T12:00:00");
// `lang` est l'étiquette BCP 47 de l'interface (fr-FR par défaut, en-US en anglais).
export const monthOf = (day: string, lang = "fr-FR") =>
  at(day).toLocaleDateString(lang, { month: "long", year: "numeric" }).replace(/^\p{Ll}/u, (c) => c.toUpperCase());
export const dayOf = (day: string, lang = "fr-FR") => at(day).toLocaleDateString(lang, { day: "numeric", month: "short" });
export const dateOf = (seconds: number, lang = "fr-FR") =>
  new Date(seconds * 1000).toLocaleDateString(lang, { day: "numeric", month: "short", year: "numeric" });

/** La chronologie par mois, du plus ancien au plus récent ; les dates lues dans un texte passent avant les dépôts du même jour. */
export function byMonth(moments: Moment[], lang = "fr-FR") {
  const groups: { month: string; key: string; moments: Moment[] }[] = [];
  const sorted = [...moments].sort((a, b) => a.sort - b.sort || Number(a.type === "dépôt") - Number(b.type === "dépôt"));
  for (const m of sorted) {
    const key = m.date.slice(0, 7);
    let group = groups[groups.length - 1];
    if (!group || group.key !== key) groups.push((group = { month: monthOf(m.date, lang), key, moments: [] }));
    group.moments.push(m);
  }
  return groups;
}

/** Relations écrites d'un côté, simples co-citations de l'autre. */
export function splitRelations(relations: Relation[]) {
  const written = relations.filter((r) => r.kind !== "together");
  const together = relations.filter((r) => r.kind === "together").sort((a, b) => b.count - a.count);
  return { written, together };
}

/** « 3 dépôts · 4 relations · de mars 2025 à décembre 2025 ». */
export function overview(page: EntityPage, lang = "fr-FR") {
  const en = lang.startsWith("en");
  const n = page.documents.length;
  const parts = [en ? `${n} item${n === 1 ? "" : "s"}` : `${n} dépôt${n > 1 ? "s" : ""}`];
  const written = page.relations.filter((r) => r.kind !== "together").length;
  if (written) parts.push(`${written} relation${written > 1 ? "s" : ""}`);
  const days = page.timeline.map((m) => m.date).sort();
  if (days.length) {
    const [first, last] = [monthOf(days[0], lang), monthOf(days[days.length - 1], lang)];
    // En anglais, les mois gardent leur majuscule.
    const show = (m: string) => (en ? m : m.toLowerCase());
    parts.push(first === last ? show(first) : en ? `from ${first} to ${last}` : `de ${show(first)} à ${show(last)}`);
  }
  return parts.join(" · ");
}

/** Le passage cité, mis en avant autour du nom (sans HTML : des morceaux à rendre côte à côte). */
export function highlight(text: string, names: string[]): { text: string; hit: boolean }[] {
  const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const flat = plain(text);
  // Les accents retirés gardent la même longueur en NFD ramené : on cherche sur une copie caractère par caractère.
  const chars = [...text];
  const flatChars = chars.map((c) => plain(c));
  const spans: [number, number][] = [];
  for (const name of names.filter((n) => n.trim().length > 1)) {
    const wanted = plain(name);
    let from = 0;
    for (;;) {
      const i = flat.indexOf(wanted, from);
      if (i < 0) break;
      spans.push([i, i + wanted.length]);
      from = i + wanted.length;
    }
  }
  if (!spans.length || flatChars.join("") !== flat) return [{ text, hit: false }];
  spans.sort((a, b) => a[0] - b[0]);
  const out: { text: string; hit: boolean }[] = [];
  let pos = 0;
  // Positions en unités de `flat` ; elles coïncident avec les caractères quand chaque caractère reste un caractère.
  const sameLength = flatChars.every((c) => c.length === 1);
  if (!sameLength) return [{ text, hit: false }];
  for (const [a, b] of spans) {
    if (a < pos) continue;
    if (a > pos) out.push({ text: chars.slice(pos, a).join(""), hit: false });
    out.push({ text: chars.slice(a, b).join(""), hit: true });
    pos = b;
  }
  if (pos < chars.length) out.push({ text: chars.slice(pos).join(""), hit: false });
  return out;
}
