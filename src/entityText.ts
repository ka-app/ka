import { computed } from "vue";
import { t, type Key } from "./i18n";
import type { Entity } from "./api";
const entityCodes = ["PER", "ORG", "LOC", "PROJECT", "TERM", "ROLE", "DATE", "MONEY", "CONTACT", "EVENT", "METHOD", "NAME"];
/** Le nom d'un type d'entité dans la langue de l'interface. */
export const entityLabel = (code: string) => t(`data.entity_${entityCodes.includes(code) ? code : "NAME"}` as Key);
/** Tous les types d'entités, pour les listes de choix. */
export const entityLabels = computed<Record<string, string>>(() =>
  Object.fromEntries(entityCodes.map((code) => [code, entityLabel(code)])),
);
export function entityText(text: string, entities: Entity[], manual: Entity[]) {
  const key = (s: string) =>
    s.normalize("NFC").toLocaleLowerCase().trim().replace(/\s+/g, " ");
  const ignored = new Set(
    manual.filter((e) => e.label === "NONE").map((e) => key(e.name)),
  );
  const labels = new Map(
    [...entities, ...manual]
      .filter((e) => e.name.trim() && e.label !== "NONE" && !ignored.has(key(e.name)))
      .map((e) => [key(e.name), e]),
  );
  const parts: { text: string; entity?: Entity }[] = [];
  const names = [...labels.keys()].sort((a, b) => b.length - a.length);
  if (!names.length) return [{ text, entity: undefined }];
  const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(
    "(?<![\\p{L}\\p{M}\\p{N}_])(?:" +
      names.map((n) => escape(n).replace(/\s+/g, "\\s+")).join("|") +
      ")(?![\\p{L}\\p{M}\\p{N}_])",
    "giu",
  );
  let cursor = 0;
  for (const match of text.matchAll(pattern)) {
    if (match.index > cursor)
      parts.push({ text: text.slice(cursor, match.index) });
    parts.push({ text: match[0], entity: labels.get(key(match[0])) });
    cursor = match.index + match[0].length;
  }
  if (cursor < text.length) parts.push({ text: text.slice(cursor) });
  return parts;
}
