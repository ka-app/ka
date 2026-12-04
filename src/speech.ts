import { computed, ref } from "vue";
import { call, type Pack } from "./api";
import { locale } from "./i18n";

export type VoiceLang = "auto" | "fr" | "en-us" | "en-gb" | "es" | "it";

export interface KokoroVoice {
  id: string;
  name: string;
  lang: Exclude<VoiceLang, "auto">;
  langLabel: string;
}

export const KOKORO_VOICES: readonly KokoroVoice[] = [
  { id: "ff_siwis", name: "Siwis", lang: "fr", langLabel: "Français" },
  { id: "af_heart", name: "Heart", lang: "en-us", langLabel: "English (US)" },
  { id: "af_bella", name: "Bella", lang: "en-us", langLabel: "English (US)" },
  { id: "am_michael", name: "Michael", lang: "en-us", langLabel: "English (US)" },
  { id: "bf_emma", name: "Emma", lang: "en-gb", langLabel: "English (UK)" },
  { id: "bm_george", name: "George", lang: "en-gb", langLabel: "English (UK)" },
  { id: "ef_dora", name: "Dora", lang: "es", langLabel: "Español" },
  { id: "if_sara", name: "Sara", lang: "it", langLabel: "Italiano" },
] as const;

const DEFAULT_VOICE_BY_LANG: Record<Exclude<VoiceLang, "auto">, string> = {
  fr: "ff_siwis",
  "en-us": "af_heart",
  "en-gb": "bf_emma",
  es: "ef_dora",
  it: "if_sara",
};

const STORE = {
  muted: "ka-voice-muted",
  autoRead: "ka-voice-autoread",
  lang: "ka-voice-lang",
  voice: "ka-voice-id",
  speed: "ka-voice-speed",
  volume: "ka-voice-volume",
} as const;

function readStr(key: string, fallback: string): string {
  try {
    return localStorage.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
}

function save(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Sans stockage local, le choix reste actif pour la session.
  }
}

function savedLang(): VoiceLang {
  const v = readStr(STORE.lang, "auto");
  return v === "fr" || v === "en-us" || v === "en-gb" || v === "es" || v === "it" ? v : "auto";
}

function savedVoice(): string {
  const v = readStr(STORE.voice, "auto");
  return v === "auto" || KOKORO_VOICES.some((item) => item.id === v) ? v : "auto";
}

function savedSpeed(): number {
  const n = Number(readStr(STORE.speed, "1"));
  return Number.isFinite(n) ? Math.min(1.4, Math.max(0.75, Math.round(n * 20) / 20)) : 1.0;
}

function savedVolume(): number {
  const n = Number(readStr(STORE.volume, "1"));
  return Number.isFinite(n) ? Math.min(1, Math.max(0, Math.round(n * 100) / 100)) : 1.0;
}

export const voiceMuted = ref(readStr(STORE.muted, "0") === "1");
export const voiceAutoRead = ref(readStr(STORE.autoRead, "1") !== "0");
export const voiceLang = ref<VoiceLang>(savedLang());
export const voiceId = ref<string>(savedVoice());
export const voiceSpeed = ref<number>(savedSpeed());
export const voiceVolume = ref<number>(savedVolume());

export const kokoroReady = ref(false);
export const synthesizing = ref(false);
export const speaking = ref(false);
export const voiceError = ref("");

export const effectiveLang = computed<Exclude<VoiceLang, "auto">>(() => {
  if (voiceLang.value !== "auto") return voiceLang.value;
  return locale.value === "fr" ? "fr" : "en-us";
});

export const effectiveVoice = computed<string>(() => {
  if (voiceId.value !== "auto") return voiceId.value;
  return DEFAULT_VOICE_BY_LANG[effectiveLang.value];
});

let currentAudio: HTMLAudioElement | undefined;
let currentUrl: string | undefined;
let epoch = 0;

function cleanupAudio() {
  if (currentAudio) {
    currentAudio.onended = null;
    currentAudio.onerror = null;
    currentAudio.pause();
    currentAudio.src = "";
    currentAudio = undefined;
  }
  if (currentUrl) {
    URL.revokeObjectURL(currentUrl);
    currentUrl = undefined;
  }
}

export function stopSpeaking() {
  epoch++;
  cleanupAudio();
  synthesizing.value = false;
  speaking.value = false;
}

export function setVoiceMuted(v: boolean) {
  voiceMuted.value = v;
  save(STORE.muted, v ? "1" : "0");
  if (v) stopSpeaking();
}

export function toggleVoiceMute() {
  setVoiceMuted(!voiceMuted.value);
}

export function setVoiceAutoRead(v: boolean) {
  voiceAutoRead.value = v;
  save(STORE.autoRead, v ? "1" : "0");
}

export function setVoiceLang(lang: VoiceLang) {
  voiceLang.value = lang;
  save(STORE.lang, lang);
  // Si une voix manuelle d'une autre langue était sélectionnée, repasse en auto pour rester cohérent.
  if (lang !== "auto" && voiceId.value !== "auto") {
    const selected = KOKORO_VOICES.find((item) => item.id === voiceId.value);
    if (selected && selected.lang !== lang) {
      voiceId.value = "auto";
      save(STORE.voice, "auto");
    }
  }
}

export function setVoiceId(id: string) {
  voiceId.value = id;
  save(STORE.voice, id);
}

export function setVoiceSpeed(speed: number) {
  const clamped = Math.min(1.4, Math.max(0.75, Math.round(speed * 20) / 20));
  voiceSpeed.value = clamped;
  save(STORE.speed, String(clamped));
}

export function setVoiceVolume(volume: number) {
  const clamped = Math.min(1, Math.max(0, Math.round(volume * 100) / 100));
  voiceVolume.value = clamped;
  save(STORE.volume, String(clamped));
  if (currentAudio) currentAudio.volume = clamped;
}

export function syncKokoroFromPacks(packs: readonly Pack[]) {
  kokoroReady.value = Boolean(packs.find((p) => p.key === "kokoro")?.ready);
}

export async function refreshKokoroReady(): Promise<boolean> {
  try {
    const packs = await call<Pack[]>("packs");
    syncKokoroFromPacks(packs);
    return kokoroReady.value;
  } catch {
    return kokoroReady.value;
  }
}

export function samplePhrase(lang: Exclude<VoiceLang, "auto"> = effectiveLang.value): string {
  switch (lang) {
    case "fr":
      return "Bonjour, je suis la voix locale de Ka. Tout fonctionne hors ligne sur ton ordinateur.";
    case "en-gb":
      return "Hello, this is Ka's local voice. Everything runs privately on your computer.";
    case "es":
      return "Hola, esta es la voz local de Ka. Todo funciona sin conexión en tu ordenador.";
    case "it":
      return "Ciao, questa è la voce locale di Ka. Tutto funziona offline sul tuo computer.";
    default:
      return "Hello, this is Ka's local voice. Everything runs privately on your computer.";
  }
}

export async function speakText(text: string, options: { auto?: boolean } = {}): Promise<void> {
  const clean = text.trim();
  if (!clean) return;
  if (options.auto) {
    if (voiceMuted.value || !voiceAutoRead.value || !kokoroReady.value) return;
  }
  stopSpeaking();
  const stamp = ++epoch;
  voiceError.value = "";
  synthesizing.value = true;
  try {
    const chosenVoice = effectiveVoice.value;
    const voiceMeta = KOKORO_VOICES.find((v) => v.id === chosenVoice);
    const chosenLang =
      voiceLang.value !== "auto" ? voiceLang.value : voiceMeta?.lang ?? effectiveLang.value;
    const res = await call<{ audio: string; sampleRate: number; duration: number }>("speak", {
      text: clean,
      voice: chosenVoice,
      lang: chosenLang,
      speed: voiceSpeed.value,
    });
    if (stamp !== epoch) return;
    if (!res.audio) {
      synthesizing.value = false;
      return;
    }
    const bin = atob(res.audio);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const blob = new Blob([bytes], { type: "audio/wav" });
    const url = URL.createObjectURL(blob);
    if (stamp !== epoch) {
      URL.revokeObjectURL(url);
      return;
    }
    const audio = new Audio(url);
    audio.volume = voiceVolume.value;
    currentAudio = audio;
    currentUrl = url;
    synthesizing.value = false;
    speaking.value = true;
    audio.onended = () => {
      if (stamp === epoch) {
        cleanupAudio();
        speaking.value = false;
      }
    };
    audio.onerror = () => {
      if (stamp === epoch) {
        cleanupAudio();
        speaking.value = false;
      }
    };
    await audio.play();
  } catch (e) {
    if (stamp === epoch) {
      synthesizing.value = false;
      speaking.value = false;
      if (!options.auto) {
        voiceError.value = String(e).replace(/^Error:\s*/, "");
      }
    }
  }
}
