// Les noms affichés de l'importance et des groupes de rappels, dans la langue de l'interface.
import { computed } from "vue";
import { t } from "./i18n";
import { levelKeys, type Level } from "./taskOrder";

export const levelName = (level: Level) => t(`data.level_${level || "none"}`);
export const levels = computed((): [Level, string][] => levelKeys.map((level) => [level, levelName(level)]));
export const horizonName = (group: number) =>
  t((["data.horizon_now", "data.horizon_week", "data.horizon_later"] as const)[group]);
