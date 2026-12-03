import { invoke } from "@tauri-apps/api/core";
import { t, intlLocale, type Key } from "./i18n";

export function call<T = unknown>(
  op: string,
  args: Record<string, unknown> = {},
): Promise<T> {
  return invoke<T>("action", { op, args });
}
export type VisualKind = "table" | "timeline" | "bars";
export type VisualRow = { label: string; value: string; index: number | null; number?: number };
export type Visual = {
  kind: VisualKind;
  title: string;
  labelHead: string;
  valueHead: string;
  rows: VisualRow[];
  rejected: VisualRow[];
  missing: string[];
  note: string | null;
  hits: Hit[];
  read: { passages: number; total: number; documents: number; chosen: string };
};
export interface Space {
  id: string;
  name: string;
  parent: string | null;
  path: string;
  depth: number;
  isolated: boolean;
  sealed: boolean;
  order: number;
  color: string | null;
  icon: string | null;
}
export const spaceColors = [
  ["blue", "#8FB8F0"], ["violet", "#C3A6EC"], ["green", "#8FD4B8"], ["coral", "#F0A99F"],
  ["yellow", "#E6CF7E"], ["turquoise", "#8ED0DE"], ["pink", "#EFA6C8"], ["olive", "#B8D487"],
] as const;
/** Le nom d'une couleur d'espace dans la langue de l'interface. */
export const colorName = (key: (typeof spaceColors)[number][0]) => t(`data.color_${key}`);
// Sans choix, la couleur suit l'ordre de création : sans doublon jusqu'à huit espaces.
export const spaceColor = (s: Space) => s.color ?? spaceColors[(s.order - 1) % spaceColors.length][1];
// L'initiale reste lisible sur une couleur choisie très sombre.
export function spaceInk(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return 0.299 * r + 0.587 * g + 0.114 * b > 130 ? "#17171A" : "#FFFFFF";
}
export interface Item {
  space?: string | null;
  id: string;
  title: string;
  kind: string;
  created: number;
  status: string;
  error: string;
}
export interface Passage {
  cid: number;
  text: string;
  page: number;
  start: number;
  end: number;
  rects: number[][] | null;
  uncertain: boolean;
}
export interface Entity {
  name: string;
  norm: string;
  label: string;
}
export interface Doc extends Item {
  body?: string;
  refs?: {
    n: number;
    source: string | null;
    cid: number | null;
    title: string | null;
  }[];
  transcript?: string;
  edited?: boolean;
  annotations?: Entity[];
  original: string;
  passages: Passage[];
  entities: Entity[];
}
export interface Hit extends Passage {
  space?: string | null;
  score?: number;
  id: string;
  title: string;
  kind: string;
}
export interface AssistLine {
  heading?: string;
  text?: string;
  index?: number | null;
  status?: "source";
  warning?: string;
}
export interface Assist {
  lines: AssistLine[];
  hits: Hit[];
  read: { passages: number; total: number; documents: number; chosen: "recent" | "name" | "search" };
}
export interface Answer {
  summary?: string;
  /** Les passages donnés au rédacteur, par leur rang dans `hits`. */
  read?: number[];
  /** Texte écrit quand rien n'est prouvé : à vérifier, peut-être à côté, ou pas trouvé. */
  written?: { kind: "check" | "near" | "missing"; lines: { text: string; index: number | null }[]; read: number[] };
  understood?: string;
  focusedSpace?: string;
  diagnostic?: string;
  mode: "extracts" | "missing" | "answer" | "calcul";
  calc?: { op: "+" | "-" | "*" | "/"; terms: { value: number; index: number | null; quote: string | null }[]; result: number };
  hits: Hit[];
  lines: { text: string; index: number | null; verified: boolean; quote?:string; verification?:string }[];
  pending: number;
  coverage?: {waiting:number;failed:number;uncertain:number};
  fallback?: string;
}
export interface Pack {
  key: string;
  title: string;
  size: number;
  ready: boolean;
  repo: string;
  license: string;
}
const kinds = ["note", "texte", "courriel", "document", "tableau", "pdf", "image", "audio"];
/** Le nom d'un type de dépôt dans la langue de l'interface. */
export const kindLabel = (kind: string) => (kinds.includes(kind) ? t(`data.kind_${kind}` as Key) : kind);
export function clock(n: number) {
  return t("data.clock", { m: Math.floor(n / 60), s: String(Math.floor(n % 60)).padStart(2, "0") });
}
export function day(n: number) {
  return new Intl.DateTimeFormat(intlLocale.value, {
    day: "numeric",
    month: "short",
    year: "numeric",
  }).format(n * 1000);
}
export function size(bytes: number) {
  const n = new Intl.NumberFormat(intlLocale.value, { maximumFractionDigits: 1 }).format(bytes / (bytes >= 1e9 ? 1e9 : 1e6));
  return t(bytes >= 1e9 ? "data.gb" : "data.mb", { n });
}
export function blobUrl(encoded: string, type: string) {
  const raw = atob(encoded);
  const bytes = Uint8Array.from(raw, (c) => c.charCodeAt(0));
  return URL.createObjectURL(new Blob([bytes], { type }));
}
