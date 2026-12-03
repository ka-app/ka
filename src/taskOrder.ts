// L'ordre des listes. Les rappels : d'abord ce qui presse (en retard ou aujourd'hui), puis les 7 prochains jours,
// puis la suite ; dans chaque groupe l'importance, puis la date. « À faire » : l'importance seule,
// l'ordre reçu (le plus récent d'abord) départage.
export type Level = "urgent" | "high" | "low" | "";
// Les noms affichés des niveaux et des groupes sont dans taskLabels.ts.
export const levelKeys: Level[] = ["urgent", "high", "low", ""];
// Pour le tri, « Aucune » vaut une importance normale : « Faible » fait descendre, jamais monter.
const ranks: Record<Level, number> = { urgent: 0, high: 1, "": 2, low: 3 };
const rank = (level: Level) => ranks[level];

/** `today` et le début de `due` s'écrivent AAAA-MM-JJ. */
export function horizon(due: string, today: string): number {
  const day = due.slice(0, 10);
  if (day <= today) return 0;
  const week = new Date(today + "T00:00:00Z");
  week.setUTCDate(week.getUTCDate() + 7);
  return day <= week.toISOString().slice(0, 10) ? 1 : 2;
}

type Item = { due: string; priority: Level };
export const sortReminders = <T extends Item>(list: T[], today: string): T[] =>
  [...list].sort(
    (a, b) =>
      horizon(a.due, today) - horizon(b.due, today) || rank(a.priority) - rank(b.priority) || a.due.localeCompare(b.due),
  );
export const sortTodos = <T extends Item>(list: T[]): T[] => [...list].sort((a, b) => rank(a.priority) - rank(b.priority));
