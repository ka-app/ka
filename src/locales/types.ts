export type Params = Record<string, string | number>;
export type Msg = string | ((p: Params) => string);
/** Une section de textes : le français doit avoir exactement les clés de l'anglais. */
export function section<const E extends Record<string, Msg>>(m: { en: E; fr: { [K in keyof E]: Msg } }) {
  return m;
}
/** « 1 dépôt », « 3 dépôts ». */
export const plural = (n: number, one: string, many: string) => (n === 1 || (n === 0 && one.startsWith("0"))) ? one : many;
