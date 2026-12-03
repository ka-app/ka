export type Side = { name: string; kind: string; documents: number; id?: string; quote?: { text: string; item: string; cid: number } | null };
export type Pair = { reason: string; keep: Side; other: Side; shared?: number };
export type Suggestion = { heard: string; canonical: string; kind: string; items: { id: string; title: string }[] };
export type Change = {
  id: number;
  action: "rename" | "yes" | "no" | "different" | "separate" | "auto";
  old: string;
  new: string;
  at: number | null;
  documents: number;
  locked: boolean;
};
export type People = {
  pairs: Pair[];
  morePairs: number;
  suggestions: Suggestion[];
  merged: { alias: string; spelled: string; canonical: string }[];
  history: Change[];
};

// Une proposition déjà posée comme doublon n'est pas répétée comme nom à corriger.
export const toCorrect = (data: People) =>
  data.suggestions.filter((s) => !data.pairs.some((p) => p.other.name === s.heard && p.keep.name === s.canonical));
