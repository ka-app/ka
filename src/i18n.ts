// Langue de l'interface. L'anglais est la langue par défaut ; le français suit la langue du système
// ou le choix fait dans les Réglages. Les textes vivent dans src/locales, une section par écran.
import { computed, ref, watch } from "vue";
import { messages, type Msg, type Params } from "./locales";
import { backendText } from "./locales/backend";

export type Locale = "en" | "fr";
export const locales: { code: Locale; name: string }[] = [
  { code: "en", name: "English" },
  { code: "fr", name: "Français" },
];
const STORE = "ka-locale";

function initial(): Locale {
  try {
    const saved = localStorage.getItem(STORE);
    if (saved === "en" || saved === "fr") return saved;
  } catch {
    // Sans stockage local, la langue du système décide.
  }
  const wanted = (navigator.languages?.length ? navigator.languages : [navigator.language]) as readonly string[];
  for (const tag of wanted) {
    const base = tag?.toLowerCase().split("-")[0];
    if (base === "fr") return "fr";
    if (base === "en") return "en";
  }
  return "en";
}

export const locale = ref<Locale>(initial());
/** Étiquette BCP 47 pour Intl (dates, nombres, tri). */
export const intlLocale = computed(() => (locale.value === "fr" ? "fr-FR" : "en-US"));

export function setLocale(next: Locale) {
  locale.value = next;
  try {
    localStorage.setItem(STORE, next);
  } catch {
    // Le choix vaut au moins pour cette session.
  }
}
watch(
  locale,
  (code) => {
    document.documentElement.lang = code;
  },
  { immediate: true },
);

type Messages = typeof messages;
type SectionKey<S extends keyof Messages> = keyof Messages[S]["en"] & string;
export type Key = { [S in keyof Messages & string]: `${S}.${SectionKey<S>}` }[keyof Messages & string];

/** Le texte d'une clé dans la langue courante. `{nom}` est remplacé par params.nom. */
export function t(key: Key, params: Params = {}): string {
  const dot = key.indexOf(".");
  const section = messages[key.slice(0, dot) as keyof Messages] as unknown as Record<Locale, Record<string, Msg>>;
  const name = key.slice(dot + 1);
  const message = section?.[locale.value]?.[name] ?? section?.en?.[name];
  if (message === undefined) return key;
  if (typeof message === "function") return message(params);
  return message.replace(/\{(\w+)\}/g, (all, p: string) => (p in params ? String(params[p]) : all));
}

/** Un nombre écrit à la manière de la langue courante. */
export const num = (n: number, options: Intl.NumberFormatOptions = {}) =>
  n.toLocaleString(intlLocale.value, options);

/** Les messages qui viennent du cœur Rust sont écrits en français : on les traduit à l'affichage. */
export function serverText(message: string): string {
  return locale.value === "fr" ? message : backendText(message);
}
/** Le texte d'une erreur, prêt à afficher. */
export const errorText = (e: unknown) => serverText(String(e).replace(/^Error: /, ""));
