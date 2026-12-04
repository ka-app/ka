import { ref } from "vue";
import { call } from "./api";

export type GlassMode = "off" | "mica" | "acrylic" | "clear";
export type PaletteId =
  | "neutral"
  | "ka"
  | "aurora"
  | "dusk"
  | "amber"
  | "emerald"
  | "midnight"
  | "custom";

export interface ThemePalette {
  id: PaletteId;
  c1: string;
  c2: string;
  accentDark: string;
  accentLight: string;
  borderDark?: string;
  borderLight?: string;
}

export const PALETTES: readonly ThemePalette[] = [
  {
    id: "neutral",
    c1: "#52525b",
    c2: "#27272a",
    accentDark: "#a8a8a8",
    accentLight: "#62626a",
  },
  {
    id: "ka",
    c1: "#2563eb",
    c2: "#38bdf8",
    accentDark: "#60a5fa",
    accentLight: "#2563eb",
    borderDark: "#1d3557",
    borderLight: "#bfdbfe",
  },
  {
    id: "aurora",
    c1: "#06b6d4",
    c2: "#8b5cf6",
    accentDark: "#22d3ee",
    accentLight: "#0891b2",
    borderDark: "#1b3a4b",
    borderLight: "#bae6fd",
  },
  {
    id: "dusk",
    c1: "#ec4899",
    c2: "#6366f1",
    accentDark: "#f472b6",
    accentLight: "#db2777",
    borderDark: "#45223d",
    borderLight: "#fbcfe8",
  },
  {
    id: "amber",
    c1: "#f59e0b",
    c2: "#ea580c",
    accentDark: "#fbbf24",
    accentLight: "#d97706",
    borderDark: "#463019",
    borderLight: "#fde68a",
  },
  {
    id: "emerald",
    c1: "#10b981",
    c2: "#0d9488",
    accentDark: "#34d399",
    accentLight: "#059669",
    borderDark: "#173c30",
    borderLight: "#a7f3d0",
  },
  {
    id: "midnight",
    c1: "#4f46e5",
    c2: "#0f766e",
    accentDark: "#818cf8",
    accentLight: "#4338ca",
    borderDark: "#26264d",
    borderLight: "#c7d2fe",
  },
  {
    id: "custom",
    c1: "#3b82f6",
    c2: "#a855f7",
    accentDark: "#60a5fa",
    accentLight: "#2563eb",
  },
] as const;

const STORE = {
  theme: "coffre-theme",
  glass: "coffre-glass",
  glassOpacity: "coffre-glass-opacity",
  palette: "coffre-palette",
  gradient: "coffre-gradient",
  gradientStrength: "coffre-gradient-strength",
  customStart: "coffre-custom-c1",
  customEnd: "coffre-custom-c2",
} as const;

function readStr(key: string, fallback: string): string {
  try {
    return localStorage.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
}

function readNum(key: string, fallback: number, min: number, max: number): number {
  const n = Number(readStr(key, String(fallback)));
  return Number.isFinite(n) ? Math.min(max, Math.max(min, Math.round(n))) : fallback;
}

function save(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Sans stockage, le choix vaut jusqu'à la fermeture.
  }
}

function validHex(v: string, fallback: string): string {
  return /^#[0-9a-fA-F]{6}$/.test(v) ? v : fallback;
}

function savedGlass(): GlassMode {
  const v = readStr(STORE.glass, "off");
  return v === "mica" || v === "acrylic" || v === "clear" ? v : "off";
}

function savedPalette(): PaletteId {
  const v = readStr(STORE.palette, "neutral");
  return PALETTES.some((p) => p.id === v) ? (v as PaletteId) : "neutral";
}

// Préférences d'affichage seulement : elles restent sur cet ordinateur, hors du coffre.
export const light = ref(readStr(STORE.theme, "dark") === "light");
export const glass = ref<GlassMode>(savedGlass());
export const glassOpacity = ref(readNum(STORE.glassOpacity, 55, 0, 100));
export const palette = ref<PaletteId>(savedPalette());
export const gradient = ref(readStr(STORE.gradient, "on") !== "off");
export const gradientStrength = ref(readNum(STORE.gradientStrength, 55, 15, 100));
export const customStart = ref(validHex(readStr(STORE.customStart, "#3b82f6"), "#3b82f6"));
export const customEnd = ref(validHex(readStr(STORE.customEnd, "#a855f7"), "#a855f7"));

let lastWindowSync = "";

function mixHex(hexA: string, hexB: string, ratioA: number): string {
  const parse = (h: string) => [
    parseInt(h.slice(1, 3), 16),
    parseInt(h.slice(3, 5), 16),
    parseInt(h.slice(5, 7), 16),
  ];
  const a = parse(hexA);
  const b = parse(hexB);
  const ch = (i: number) =>
    Math.round(a[i] * ratioA + b[i] * (1 - ratioA))
      .toString(16)
      .padStart(2, "0");
  return `#${ch(0)}${ch(1)}${ch(2)}`;
}

export function currentPaletteColors(): {
  c1: string;
  c2: string;
  accent: string;
  border?: string;
} {
  const entry = PALETTES.find((p) => p.id === palette.value) ?? PALETTES[0];
  if (entry.id === "custom") {
    const c1 = customStart.value;
    const c2 = customEnd.value;
    return {
      c1,
      c2,
      accent: light.value ? mixHex(c1, "#111116", 0.8) : mixHex(c1, "#ffffff", 0.72),
      border: light.value ? mixHex(c1, "#d4d4d8", 0.25) : mixHex(c1, "#222226", 0.35),
    };
  }
  return {
    c1: entry.c1,
    c2: entry.c2,
    accent: light.value ? entry.accentLight : entry.accentDark,
    border: light.value ? entry.borderLight : entry.borderDark,
  };
}

export function applyTheme(forceWindow = false) {
  const root = document.documentElement;
  const mode = light.value ? "light" : "dark";
  const colors = currentPaletteColors();

  root.dataset.theme = mode;
  root.dataset.glass = glass.value;
  root.dataset.palette = palette.value;
  root.dataset.gradient = gradient.value ? "on" : "off";

  root.style.setProperty("--theme-c1", colors.c1);
  root.style.setProperty("--theme-c2", colors.c2);
  root.style.setProperty("--theme-accent", colors.accent);

  // Opacité du voile de verre (0 % = transparence maximale, 100 % = totalement opaque).
  const baseAlpha = glassOpacity.value / 100;
  const shellAlpha =
    glass.value === "clear"
      ? baseAlpha
      : glass.value === "acrylic"
        ? baseAlpha * baseAlpha * 0.65 + baseAlpha * 0.35
        : glass.value === "mica"
          ? baseAlpha * baseAlpha * 0.6 + baseAlpha * 0.4
          : 1;
  const cardAlpha =
    glass.value === "clear"
      ? Math.min(1, baseAlpha * 0.85 + 0.15)
      : glass.value === "acrylic" || glass.value === "mica"
        ? Math.min(1, baseAlpha * 0.8 + 0.2)
        : 1;
  root.style.setProperty("--glass-alpha", shellAlpha.toFixed(3));
  root.style.setProperty("--glass-card-alpha", cardAlpha.toFixed(3));

  // Intensité du dégradé adaptée au mode sombre / clair pour garder une lecture nette.
  const strength = gradientStrength.value / 100;
  const gradScale = glass.value !== "off" ? (light.value ? 0.22 : 0.3) : light.value ? 0.24 : 0.36;
  root.style.setProperty("--grad-alpha", (strength * gradScale).toFixed(3));
  root.style.setProperty("--grad-alpha-soft", (strength * gradScale * 0.6).toFixed(3));

  const syncKey = `${mode}|${glass.value}|${colors.border ?? ""}`;
  if (forceWindow || syncKey !== lastWindowSync) {
    lastWindowSync = syncKey;
    void call("window_theme", {
      theme: mode,
      glass: glass.value,
      border: colors.border ?? null,
    }).catch(() => undefined);
  }
}

export function setLight(v: boolean) {
  light.value = v;
  save(STORE.theme, v ? "light" : "dark");
  applyTheme();
}

export function toggleTheme() {
  setLight(!light.value);
}

export function setGlass(mode: GlassMode) {
  glass.value = mode;
  save(STORE.glass, mode);
  applyTheme();
}

export function setGlassOpacity(v: number) {
  const clamped = Math.min(100, Math.max(0, Math.round(v)));
  glassOpacity.value = clamped;
  save(STORE.glassOpacity, String(clamped));
  applyTheme();
}

export function setPalette(id: PaletteId) {
  palette.value = id;
  save(STORE.palette, id);
  applyTheme();
}

export function setGradient(v: boolean) {
  gradient.value = v;
  save(STORE.gradient, v ? "on" : "off");
  applyTheme();
}

export function setGradientStrength(v: number) {
  const clamped = Math.min(100, Math.max(15, Math.round(v)));
  gradientStrength.value = clamped;
  save(STORE.gradientStrength, String(clamped));
  applyTheme();
}

export function setCustomColors(start: string, end: string) {
  customStart.value = validHex(start, customStart.value);
  customEnd.value = validHex(end, customEnd.value);
  save(STORE.customStart, customStart.value);
  save(STORE.customEnd, customEnd.value);
  if (palette.value !== "custom") {
    palette.value = "custom";
    save(STORE.palette, "custom");
  }
  applyTheme();
}

export function resetAppearance() {
  light.value = false;
  glass.value = "off";
  glassOpacity.value = 55;
  palette.value = "neutral";
  gradient.value = true;
  gradientStrength.value = 55;
  customStart.value = "#3b82f6";
  customEnd.value = "#a855f7";
  save(STORE.theme, "dark");
  save(STORE.glass, "off");
  save(STORE.glassOpacity, "55");
  save(STORE.palette, "neutral");
  save(STORE.gradient, "on");
  save(STORE.gradientStrength, "55");
  save(STORE.customStart, "#3b82f6");
  save(STORE.customEnd, "#a855f7");
  applyTheme(true);
}
