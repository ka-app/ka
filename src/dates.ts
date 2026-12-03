import { intlLocale } from "./i18n";
const at = (day: string) => new Date(day + "T12:00");
export const shortDay = (day: string) => at(day).toLocaleDateString(intlLocale.value, { weekday: "short", day: "numeric", month: "short" });
export const longDay = (day: string) => at(day).toLocaleDateString(intlLocale.value, { weekday: "long", day: "numeric", month: "long" });
