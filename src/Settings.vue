<script setup lang="ts">
import NetworkHistory from "./NetworkHistory.vue";
import FluidSelect from "./FluidSelect.vue";
import { onMounted, computed, watch, ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { Moon, Sun, Square, Layers, Sparkles, Eye, Check, RotateCcw, Volume2, VolumeX } from "@lucide/vue";
import {
  downloadPacks,
  transfer,
  transferResult,
  transferRevision,
} from "./downloads";
import { call, size, type Pack, type Item } from "./api";
import { t, errorText, serverText, locale, locales, setLocale, type Locale, type Key } from "./i18n";
import {
  KOKORO_VOICES,
  kokoroReady,
  voiceMuted,
  voiceAutoRead,
  voiceLang,
  voiceId,
  voiceSpeed,
  voiceVolume,
  speaking,
  synthesizing,
  voiceError,
  setVoiceMuted,
  setVoiceAutoRead,
  setVoiceLang,
  setVoiceId,
  setVoiceSpeed,
  setVoiceVolume,
  syncKokoroFromPacks,
  speakText,
  stopSpeaking,
  samplePhrase,
  type VoiceLang,
} from "./speech";
import {
  PALETTES,
  light,
  glass,
  glassOpacity,
  palette,
  gradient,
  gradientStrength,
  customStart,
  customEnd,
  setLight,
  setGlass,
  setGlassOpacity,
  setPalette,
  setGradient,
  setGradientStrength,
  setCustomColors,
  resetAppearance,
  type PaletteId,
} from "./theme";
const props = defineProps<{
  session: string;
  path: string;
  initial?: string;
}>();
const emit = defineEmits<{
  close: [];
  reset: [{ session: string; path: string; items: Item[] }];
  lock: [];
  activity: [];
  error: [string];
  guide: [];
}>();
const tab = ref(props.initial ?? "coffre"),
  packs = ref<Pack[]>([]),
  confirm = ref<Pack>(),
  loading = ref(""),
  confirmAll = ref(false),
  info = ref(""),
  log = ref(""),
  watched = ref(""),
  queue = ref<{ pending: number; voice: number; retrying: number; failed: number }>();
async function retryFailed() {
  try {
    const count = await api<number>("retry_failed");
    info.value = count ? t("settings.requeued", { n: count }) : t("settings.noFailed");
    queue.value = await api("ingest_status");
    emit("activity");
  } catch (e) {
    info.value = String(e);
  }
}
const resetPhrase = ref(""),
  resetEntry = ref("");
async function prepareReset() {
  try {
    resetPhrase.value = await api<string>("reset_challenge");
    resetEntry.value = "";
    info.value = "";
  } catch (err) {
    info.value = errorText(err);
  }
}
async function confirmReset() {
  loading.value = "reset";
  try {
    const result = await api<{ session: string; path: string; items: Item[] }>(
      "reset_confirm",
      { confirmation: resetEntry.value },
    );
    emit("reset", result);
  } catch (err) {
    info.value = errorText(err);
  } finally {
    loading.value = "";
  }
}
const writer = ref("gemma");
const device = ref<{ choice: string; runtime: boolean; freeMib: number | null; neededMib: number; lastOnGpu: boolean; runtimes?: string[]; gpus?: { name: string; totalMib: number; integrated: boolean }[] }>(),
  models = ref<{ offline: boolean; reusable: { path: string; count: number } | null }>({ offline: false, reusable: null });
async function changeDevice(choice: string) {
  try {
    await api("device_set", { choice });
    device.value = await api("device_get");
  } catch (e) {
    info.value = errorText(e);
  }
}
async function reuseModels() {
  loading.value = "local";
  info.value = t("settings.checkingExisting");
  try {
    packs.value = await api<Pack[]>("import_models", { path: models.value.reusable?.path });
    models.value = await api("models_context");
    info.value = t("settings.reused");
    emit("activity");
  } catch (e) {
    info.value = errorText(e);
  } finally {
    loading.value = "";
  }
}
async function changeWriter(model: string) {
  try {
    writer.value = await api<string>("writer_set", { model });
  } catch (e) {
    info.value = errorText(e);
  }
}
const license = ref<{ mode: string; days?: number; testPurchase?: boolean }>({ mode: "preview" }),
  activation = ref(""),
  availableVersion = ref("");
async function testPurchase() {
  try {
    license.value = await api<typeof license.value>("test_purchase");
    info.value = t("settings.testLicense");
  } catch (e) { info.value = errorText(e); }
}
async function activate() {
  try {
    license.value = await api<typeof license.value>("license_activate", {
      token: activation.value,
    });
    activation.value = "";
  } catch (e) {
    info.value = errorText(e);
  }
}
async function updateApp(install = false) {
  loading.value = "updater";
  try {
    const r = await api<{ available: boolean; version?: string }>(
      install ? "update_install" : "update_check",
    );
    availableVersion.value = r.version ?? "";
    info.value = install
      ? t("settings.updateInstalled")
      : r.available
        ? t("settings.updateAvailable")
        : t("settings.upToDate");
  } catch (e) {
    info.value = errorText(e);
  } finally {
    loading.value = "";
  }
}
const remembered = ref(false);
// Profil de la machine choisi au premier lancement : il fixe les modèles de « Tout installer ».
const profile = ref<{ tier: string; packs: string[] }>(),
  updateInfo = ref({ channel: false, on: false });
async function toggleUpdates(event: Event) {
  try {
    updateInfo.value.on = await api<boolean>("updates_set", { on: (event.target as HTMLInputElement).checked });
  } catch (e) {
    info.value = String(e);
  }
}
const remaining = computed(() =>
  packs.value.filter((p) =>
    !p.ready && (profile.value ? profile.value.packs.includes(p.key) : !["writer_large", "writer"].includes(p.key)),
  ),
);
const pendingBytes = computed(() =>
  remaining.value.reduce((n, p) => n + p.size, 0),
);
const current = ref(""),
  next = ref(""),
  changing = ref(false);
async function changePassword() {
  loading.value = "password";
  info.value = "";
  try {
    info.value = serverText(await api<string>("change_password", {
      current: current.value,
      next: next.value,
    }));
    current.value = "";
    next.value = "";
    changing.value = false;
    await update();
  } catch (err) {
    info.value = errorText(err);
  } finally {
    loading.value = "";
  }
}
watch(transferRevision, async () => {
  try {
    packs.value = await api<Pack[]>("packs");
    syncKokoroFromPacks(packs.value);
    emit("activity");
  } catch (err) {
    info.value = errorText(err);
  }
});
function api<T>(op: string, params = {}) {
  return call<T>(op, { session: props.session, ...params });
}
async function update() {
  remembered.value = (
    await api<{ remembered: boolean }>("inspect", { path: props.path })
  ).remembered;
  packs.value = await api<Pack[]>("packs");
  syncKokoroFromPacks(packs.value);
  writer.value = await api<string>("writer_get");
  device.value = await api("device_get");
  models.value = await api("models_context");
  license.value = await api<typeof license.value>("license_status");
  watched.value = (await api<string>("watch_get")) || "";
  queue.value = await api("ingest_status");
  feedback.value = await api("feedback_summary");
  const machine = await api<{ profile: { tier: string; packs: string[] }; updateChannel: boolean; updates: boolean }>("machine");
  profile.value = machine.profile;
  updateInfo.value = { channel: machine.updateChannel, on: machine.updates };
}
onMounted(async () => {
  try {
    await update();
  } catch (e) {
    info.value = errorText(e);
  }
});
function install(key?: string) {
  confirm.value = undefined;
  confirmAll.value = false;
  info.value = "";
  void downloadPacks(key);
}
const feedback = ref({ total: 0, up: 0, down: 0, reasons: {} as Record<string, number>, shownWhenDown: {} as Record<string, number> }),
  forgetting = ref(false);
const counted = (counts: Record<string, number>) => Object.entries(counts).map(([name, n]) => t("settings.counted", { name: serverText(name), n })).join(" · ");
async function exportFeedback() {
  const target = await open({ directory: true, title: t("settings.exportFeedbackTitle") });
  if (!target) return;
  try {
    const out = await api<{ path: string; count: number; excluded: number }>("feedback_export", { target });
    info.value = t("settings.feedbackExported", { n: out.count, path: out.path }) +
      (out.excluded ? t("settings.feedbackExcluded", { n: out.excluded }) : "");
  } catch (e) {
    info.value = errorText(e);
  }
}
async function clearFeedback() {
  try {
    await api("feedback_clear");
    feedback.value = await api("feedback_summary");
    forgetting.value = false;
    info.value = t("settings.feedbackCleared");
  } catch (e) {
    info.value = errorText(e);
  }
}
async function folder(op: "backup" | "export_all" | "watch_set") {
  const target = await open({
    directory: true,
    title:
      op === "backup"
        ? t("settings.backupTitle")
        : op === "export_all"
          ? t("app.exportPlain")
          : t("settings.watchTitle"),
  });
  if (!target) return;
  loading.value = op;
  info.value = "";
  try {
    const path = await api<string>(op, { target, path: target });
    if (op === "watch_set") {
      watched.value = path;
      info.value = t("settings.watchSet");
      emit("activity");
    } else
      info.value =
        op === "backup"
          ? t("settings.backupDone", { path })
          : t("settings.exportDone", { path });
  } catch (e) {
    info.value = errorText(e);
  } finally {
    loading.value = "";
  }
}
async function journal() {
  tab.value = "journal";
  try {
    log.value = await api<string>("network_log");
  } catch (e) {
    info.value = errorText(e);
  }
}
async function localModels() {
  const path = await open({
    directory: true,
    title: t("settings.modelsFolderTitle"),
  });
  if (!path) return;
  loading.value = "local";
  info.value = t("settings.checkingLocal");
  try {
    packs.value = await api<Pack[]>("import_models", { path });
    info.value = t("settings.localInstalled");
    emit("activity");
  } catch (e) {
    info.value = errorText(e);
  } finally {
    loading.value = "";
  }
}
const paletteKeys: Record<PaletteId, Key> = {
  neutral: "settings.paletteNeutral",
  ka: "settings.paletteKa",
  aurora: "settings.paletteAurora",
  dusk: "settings.paletteDusk",
  amber: "settings.paletteAmber",
  emerald: "settings.paletteEmerald",
  midnight: "settings.paletteMidnight",
  custom: "settings.paletteCustom",
};
function swatchBackground(id: PaletteId, c1: string, c2: string): string {
  if (id === "neutral") {
    return light.value
      ? "linear-gradient(135deg, #f4f4f5, #d4d4d8)"
      : "linear-gradient(135deg, #27272a, #121214)";
  }
  const start = id === "custom" ? customStart.value : c1;
  const end = id === "custom" ? customEnd.value : c2;
  return `linear-gradient(135deg, ${start}, ${end})`;
}
const voiceLangOptions = computed(() => [
  { value: "auto", label: t("settings.voiceLangAuto") },
  { value: "fr", label: "Français" },
  { value: "en-us", label: "English (US)" },
  { value: "en-gb", label: "English (UK)" },
  { value: "es", label: "Español" },
  { value: "it", label: "Italiano" },
]);
const voiceSpeakerOptions = computed(() => {
  const list =
    voiceLang.value === "auto"
      ? KOKORO_VOICES
      : KOKORO_VOICES.filter((v) => v.lang === voiceLang.value);
  return [
    { value: "auto", label: t("settings.voiceSpeakerAuto") },
    ...list.map((v) => ({ value: v.id, label: `${v.name} · ${v.langLabel}` })),
  ];
});
function testKokoroVoice() {
  if (speaking.value || synthesizing.value) {
    stopSpeaking();
    return;
  }
  void speakText(samplePhrase());
}
function goInstallKokoro() {
  tab.value = "modeles";
  const k = packs.value.find((p) => p.key === "kokoro");
  if (k && !k.ready && !models.value.offline) {
    confirm.value = k;
    confirmAll.value = false;
  }
}
</script>
<template>
  <section
    class="sheet settings"
    :class="{ 'appearance-live': tab === 'apparence' }"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
  >
    <header>
      <h2 id="settings-title">{{ t("settings.title") }}</h2>
      <button class="back" autofocus @click="emit('close')">{{ t("common.close") }}</button>
    </header>
    <nav v-fluid="{ items: 'button', selected: '.active' }" :aria-label="t('settings.sections')">
      <button :class="{ active: tab === 'coffre' }" :aria-current="tab === 'coffre' ? 'page' : undefined" @click="tab = 'coffre'">
        {{ t("settings.tabVault") }}</button
      ><button :class="{ active: tab === 'apparence' }" :aria-current="tab === 'apparence' ? 'page' : undefined" @click="tab = 'apparence'">
        {{ t("settings.tabAppearance") }}</button
      ><button :class="{ active: tab === 'modeles' }" :aria-current="tab === 'modeles' ? 'page' : undefined" @click="tab = 'modeles'">
        {{ t("settings.tabModels") }}</button
      ><button :class="{ active: tab === 'journal' }" :aria-current="tab === 'journal' ? 'page' : undefined" @click="journal">
        {{ t("settings.tabNetwork") }}
      </button>
    </nav>
    <div v-if="tab === 'apparence'" class="appearance-pane">
      <div class="appearance-card">
        <div class="appearance-card-head">
          <h3>{{ t("settings.appearanceMode") }}</h3>
        </div>
        <div
          class="appearance-segment"
          v-fluid="{ items: 'button', selected: 'button[aria-pressed=true]' }"
          role="group"
          :aria-label="t('settings.appearanceMode')"
        >
          <button type="button" :aria-pressed="!light" @click="setLight(false)">
            <Moon aria-hidden="true" />
            <span>{{ t("settings.modeDark") }}</span>
          </button>
          <button type="button" :aria-pressed="light" @click="setLight(true)">
            <Sun aria-hidden="true" />
            <span>{{ t("settings.modeLight") }}</span>
          </button>
        </div>
      </div>

      <div class="appearance-card">
        <div class="appearance-card-head">
          <h3>{{ t("settings.glassTitle") }}</h3>
        </div>
        <div
          class="appearance-segment"
          v-fluid="{ items: 'button', selected: 'button[aria-pressed=true]' }"
          role="group"
          :aria-label="t('settings.glassTitle')"
        >
          <button type="button" :aria-pressed="glass === 'off'" @click="setGlass('off')">
            <Square aria-hidden="true" />
            <span>{{ t("settings.glassOff") }}</span>
          </button>
          <button type="button" :aria-pressed="glass === 'mica'" @click="setGlass('mica')">
            <Layers aria-hidden="true" />
            <span>{{ t("settings.glassMica") }}</span>
          </button>
          <button type="button" :aria-pressed="glass === 'acrylic'" @click="setGlass('acrylic')">
            <Sparkles aria-hidden="true" />
            <span>{{ t("settings.glassAcrylic") }}</span>
          </button>
          <button type="button" :aria-pressed="glass === 'clear'" @click="setGlass('clear')">
            <Eye aria-hidden="true" />
            <span>{{ t("settings.glassClear") }}</span>
          </button>
        </div>
        <p class="appearance-hint">{{ t("settings.glassHint") }}</p>
        <div v-if="glass !== 'off'" class="appearance-slider-row">
          <div class="appearance-slider-label">
            <span>{{ t("settings.glassOpacity") }}</span>
            <strong>{{ glassOpacity }}%</strong>
          </div>
          <input
            class="appearance-range"
            type="range"
            min="0"
            max="100"
            step="1"
            :value="glassOpacity"
            :aria-label="t('settings.glassOpacity')"
            @input="setGlassOpacity(Number(($event.target as HTMLInputElement).value))"
          />
        </div>
      </div>

      <div class="appearance-card">
        <div class="appearance-card-head">
          <h3>{{ t("settings.paletteTitle") }}</h3>
        </div>
        <div class="palette-grid" role="group" :aria-label="t('settings.paletteTitle')">
          <button
            v-for="p in PALETTES"
            :key="p.id"
            type="button"
            class="palette-swatch"
            :aria-pressed="palette === p.id"
            @click="setPalette(p.id)"
          >
            <span class="palette-preview" :style="{ background: swatchBackground(p.id, p.c1, p.c2) }" aria-hidden="true" />
            <span class="palette-name">
              <span>{{ t(paletteKeys[p.id]) }}</span>
              <Check v-if="palette === p.id" aria-hidden="true" />
            </span>
          </button>
        </div>
        <div v-if="palette === 'custom'" class="custom-colors">
          <label class="color-pick">
            <span>{{ t("settings.customStart") }}</span>
            <input
              type="color"
              :value="customStart"
              @input="setCustomColors(($event.target as HTMLInputElement).value, customEnd)"
            />
          </label>
          <label class="color-pick">
            <span>{{ t("settings.customEnd") }}</span>
            <input
              type="color"
              :value="customEnd"
              @input="setCustomColors(customStart, ($event.target as HTMLInputElement).value)"
            />
          </label>
        </div>
      </div>

      <div class="appearance-card">
        <div class="appearance-card-head">
          <h3>{{ t("settings.gradientTitle") }}</h3>
        </div>
        <label class="appearance-toggle">
          <span>{{ t("settings.gradientEnable") }}</span>
          <input
            type="checkbox"
            :checked="gradient"
            @change="setGradient(($event.target as HTMLInputElement).checked)"
          />
        </label>
        <div v-if="gradient && palette !== 'neutral'" class="appearance-slider-row">
          <div class="appearance-slider-label">
            <span>{{ t("settings.gradientStrength") }}</span>
            <strong>{{ gradientStrength }}%</strong>
          </div>
          <input
            class="appearance-range"
            type="range"
            min="15"
            max="100"
            step="1"
            :value="gradientStrength"
            :aria-label="t('settings.gradientStrength')"
            @input="setGradientStrength(Number(($event.target as HTMLInputElement).value))"
          />
        </div>
      </div>

      <div class="appearance-foot">
        <button type="button" class="control" @click="resetAppearance">
          <RotateCcw :size="14" aria-hidden="true" />
          {{ t("settings.appearanceReset") }}
        </button>
      </div>
    </div>
    <div v-if="tab === 'coffre'" v-fluid="{ items: '.setting-row' }" class="settings-content">
      <div class="prefs">
        <h3>{{ t("settings.languageTitle") }}</h3>
        <div class="setting-field">
          <span>{{ t("common.language") }}</span>
          <FluidSelect
            :model-value="locale"
            :aria-label="t('common.language')"
            align="end"
            :options="locales.map((l) => ({ value: l.code, label: l.name, lang: l.code }))"
            @update:model-value="(v) => setLocale(v as Locale)"
          />
        </div>
        <p class="secondary">{{ t("settings.languageNote") }}</p>
        <button class="control" @click="emit('guide')">{{ t("settings.replayGuide") }}</button>
      </div>
      <div class="appearance-card voice-card">
        <div class="appearance-card-head">
          <h3>{{ t("settings.voiceTitle") }}</h3>
          <span v-if="kokoroReady" class="voice-badge ready">{{ t("settings.voiceReady") }}</span>
        </div>
        <template v-if="!kokoroReady">
          <p class="appearance-hint">{{ t("settings.voiceInstallHint") }}</p>
          <div class="voice-card-actions">
            <button type="button" class="control" @click="goInstallKokoro">
              <Volume2 :size="14" aria-hidden="true" />
              {{ t("settings.voiceInstallNow") }}
            </button>
          </div>
        </template>
        <label class="appearance-toggle">
          <span>{{ t("settings.voiceAutoRead") }}</span>
          <input
            type="checkbox"
            :checked="voiceAutoRead"
            @change="setVoiceAutoRead(($event.target as HTMLInputElement).checked)"
          />
        </label>
        <label class="appearance-toggle">
          <span>{{ t("settings.voiceMuted") }}</span>
          <input
            type="checkbox"
            :checked="voiceMuted"
            @change="setVoiceMuted(($event.target as HTMLInputElement).checked)"
          />
        </label>
        <div class="setting-field">
          <span>{{ t("settings.voiceLang") }}</span>
          <FluidSelect
            :model-value="voiceLang"
            :aria-label="t('settings.voiceLang')"
            align="end"
            :options="voiceLangOptions"
            @update:model-value="(v) => setVoiceLang(v as VoiceLang)"
          />
        </div>
        <div class="setting-field">
          <span>{{ t("settings.voiceSpeaker") }}</span>
          <FluidSelect
            :model-value="voiceId"
            :aria-label="t('settings.voiceSpeaker')"
            align="end"
            :options="voiceSpeakerOptions"
            @update:model-value="setVoiceId"
          />
        </div>
        <div class="appearance-slider-row">
          <div class="appearance-slider-label">
            <span>{{ t("settings.voiceVolume") }}</span>
            <strong>{{ Math.round(voiceVolume * 100) }} %</strong>
          </div>
          <input
            class="appearance-range"
            type="range"
            min="0"
            max="1"
            step="0.01"
            :value="voiceVolume"
            :aria-label="t('settings.voiceVolume')"
            @input="setVoiceVolume(Number(($event.target as HTMLInputElement).value))"
          />
        </div>
        <div class="appearance-slider-row">
          <div class="appearance-slider-label">
            <span>{{ t("settings.voiceSpeed") }}</span>
            <strong>{{ voiceSpeed.toFixed(2) }}×</strong>
          </div>
          <input
            class="appearance-range"
            type="range"
            min="0.75"
            max="1.4"
            step="0.05"
            :value="voiceSpeed"
            :aria-label="t('settings.voiceSpeed')"
            @input="setVoiceSpeed(Number(($event.target as HTMLInputElement).value))"
          />
        </div>
        <div v-if="kokoroReady" class="voice-card-actions">
          <button type="button" class="control" @click="testKokoroVoice">
            <Square v-if="speaking" :size="13" aria-hidden="true" />
            <VolumeX v-else-if="voiceMuted" :size="14" aria-hidden="true" />
            <Volume2 v-else :size="14" aria-hidden="true" />
            {{
              synthesizing
                ? t("settings.voiceSynthesizing")
                : speaking
                  ? t("settings.voiceStop")
                  : t("settings.voiceTest")
            }}
          </button>
        </div>
        <p v-if="voiceError" class="appearance-hint">{{ serverText(voiceError) }}</p>
      </div>
      <div v-if="license.mode !== 'preview'" class="prefs">
        <h3>{{ t("settings.license") }}</h3>
        <p>
          {{
            license.mode === "licensed"
              ? t("settings.licensed")
              : license.mode === "trial"
                ? t("settings.trialDays", { n: license.days ?? 0 })
                : t("settings.trialOver")
          }}
        </p>
        <div v-if="license.testPurchase && license.mode !== 'licensed'">
          <p>{{ t("settings.testBuild") }}</p>
          <button class="control" @click="testPurchase">{{ t("settings.simulatePurchase") }}</button>
        </div>
        <form v-if="license.mode !== 'licensed'" @submit.prevent="activate">
          <label>{{ t("settings.licenseKey") }}<textarea v-model="activation" required /></label
          ><button class="control">{{ t("settings.activateOffline") }}</button>
        </form>
        <template v-else
          ><button
            class="control"
            :disabled="!!loading"
            @click="updateApp(false)"
          >
            {{ t("settings.checkUpdates") }}
          </button>
          <button
            v-if="availableVersion"
            class="control"
            :disabled="!!loading"
            @click="updateApp(true)"
          >
            {{ t("settings.installVersion", { version: availableVersion }) }}
          </button></template
        >
      </div>
      <div v-if="updateInfo.channel" class="prefs">
        <h3>{{ t("settings.updatesTitle") }}</h3>
        <label class="check-row"
          ><input type="checkbox" :checked="updateInfo.on" @change="toggleUpdates" /> {{ t("settings.checkAtStart") }}</label
        >
        <p class="secondary">{{ t("settings.updatesPrivacy") }}</p>
        <template v-if="license.mode === 'preview'"
          ><button class="control" :disabled="!!loading" @click="updateApp(false)">
            {{ t("settings.checkNow") }}</button
          ><button v-if="availableVersion" class="control" :disabled="!!loading" @click="updateApp(true)">
            {{ t("settings.installVersion", { version: availableVersion }) }}
          </button></template
        >
      </div>
      <p class="path">{{ path }}</p>
      <button
        class="setting-row"
        :disabled="!!loading"
        @click="folder('backup')"
      >
        <strong>{{ t("settings.backup") }}</strong
        ><small>{{ t("settings.backupHelp") }}</small>
      </button>
      <button
        class="setting-row"
        :disabled="!!loading"
        @click="folder('export_all')"
      >
        <strong>{{ t("app.exportPlain") }}</strong
        ><small>{{ t("settings.exportHelp") }}</small>
      </button>
      <div class="prefs">
        <h3>{{ t("settings.feedbackTitle") }}</h3>
        <p v-if="!feedback.total">{{ t("settings.noFeedback") }}</p>
        <template v-else>
          <p>{{ t("settings.feedbackCounts", { total: feedback.total, up: feedback.up, down: feedback.down }) }}</p>
          <p v-if="counted(feedback.reasons)">{{ t("settings.reasons", { list: counted(feedback.reasons) }) }}</p>
          <p v-if="counted(feedback.shownWhenDown)">{{ t("settings.shownWhenDown", { list: counted(feedback.shownWhenDown) }) }}</p>
          <button class="control" @click="exportFeedback">{{ t("app.exportPlain") }}</button>
          <button v-if="!forgetting" class="control" @click="forgetting = true">{{ t("settings.clearFeedback") }}</button>
          <button v-else class="control" @click="clearFeedback">{{ t("settings.confirmClear") }}</button>
          <p><small>{{ t("settings.feedbackExportWarning") }}</small></p>
        </template>
      </div>
      <button
        class="setting-row"
        :disabled="!!loading"
        @click="folder('watch_set')"
      >
        <strong>{{ t("settings.watched") }}</strong
        ><small>{{
          watched || t("settings.watchedHelp")
        }}</small>
      </button>
      <button
        v-if="watched"
        class="small-link"
        @click="
          async () => {
            await api('watch_set', { path: '' });
            watched = '';
          }
        "
      >
        {{ t("settings.stopWatching") }}
      </button>
      <div v-if="queue && (queue.pending || queue.voice || queue.failed)" class="setting-row">
        <strong>{{ t("settings.importQueue") }}</strong>
        <small
          >{{ t("settings.queuePending", { n: queue.pending }) }}<template v-if="queue.retrying">
            · {{ t("settings.queueRetrying", { n: queue.retrying }) }}</template
          ><template v-if="queue.voice"> · {{ t("settings.queueVoice", { n: queue.voice }) }}</template
          ><template v-if="queue.failed"> · {{ t("settings.queueFailed", { n: queue.failed }) }}</template></small
        >
        <button v-if="queue.failed" class="control" @click="retryFailed">{{ t("settings.retryFailed") }}</button>
      </div>
      <button
        class="setting-row"
        @click="
          async () => {
            try {
              remembered = await api<boolean>('remember', {
                enabled: !remembered,
              });
              info = remembered
                ? t('settings.keyRemembered')
                : t('settings.keyForgotten');
            } catch (e) {
              info = errorText(e);
            }
          }
        "
      >
        <strong>{{
          remembered
            ? t("settings.forgetKey")
            : t("settings.rememberKey")
        }}</strong
        ><small>{{ t("settings.keychainHelp") }}</small>
      </button>
      <button
        class="setting-row"
        @click="
          changing = !changing;
          current = '';
          next = '';
        "
      >
        <strong>{{ t("settings.changePassword") }}</strong
        ><small>{{ t("settings.passwordRule") }}</small>
      </button>
      <form v-if="changing" class="prefs" @submit.prevent="changePassword">
        <label
          >{{ t("settings.currentPassword") }}<input
            v-model="current"
            type="password"
            autocomplete="current-password"
            required
        /></label>
        <label
          >{{ t("settings.newPassword") }}<input
            v-model="next"
            type="password"
            autocomplete="new-password"
            required
            minlength="10"
        /></label>
        <button class="action-button" :disabled="!!loading">
          {{ t("settings.updatePassword") }}
        </button>
      </form>
      <button class="setting-row" @click="emit('lock')">
        <strong>{{ t("settings.lock") }}</strong
        ><small>{{ t("settings.lockHelp") }}</small>
      </button>
      <div class="keyboard-list" role="list" :aria-label="t('settings.shortcuts')">
        <span role="listitem">{{ t("app.backToField") }} <kbd>Ctrl / ⌘ K</kbd></span
        ><span role="listitem">{{ t("settings.quickCapture") }} <kbd>{{ t("settings.quickCaptureKeys") }}</kbd></span
        ><span role="listitem">{{ t("settings.importFiles") }} <kbd>Ctrl / ⌘ O</kbd></span
        ><span role="listitem">{{ t("settings.goBack") }} <kbd>Esc</kbd></span>
      </div>
      <div class="reset-area">
        <button v-if="!resetPhrase" class="danger-action" @click="prepareReset">
          {{ t("settings.resetVault") }}
        </button>
        <form v-else class="prefs" @submit.prevent="confirmReset">
          <h3>{{ t("settings.resetTitle") }}</h3>
          <p>{{ t("settings.resetText") }}</p>
          <label
            >{{ t("settings.copyPhrase") }} <code>{{ resetPhrase }}</code
            ><input
              v-model="resetEntry"
              :aria-label="t('settings.resetPhrase')"
              autocomplete="off"
              spellcheck="false"
              @paste.prevent
              @drop.prevent
          /></label>
          <div>
            <button
              class="danger-action"
              :disabled="!!loading || resetEntry !== resetPhrase"
            >
              {{ t("settings.eraseForever") }}
            </button>
            <button
              class="control"
              type="button"
              @click="
                resetPhrase = '';
                resetEntry = '';
              "
            >
              {{ t("common.cancel") }}
            </button>
          </div>
        </form>
      </div>
      <button class="small-link" @click="api('quit')">{{ t("settings.quit") }}</button>
    </div>
    <div v-if="tab === 'modeles'" class="settings-content">
      <p class="secondary">{{ t("settings.modelsIntro") }}</p>
      <div class="setting-field">
        <span>{{ t("settings.answerProfile") }}</span>
        <FluidSelect
          :model-value="writer"
          :aria-label="t('settings.answerProfile')"
          align="end"
          :options="[
            { value: 'gemma', label: t('settings.profileDefault') },
            { value: 'writer', label: 'Qwen 2B' },
            { value: 'writer_large', label: t('settings.profileLarge') },
          ]"
          @update:model-value="changeWriter"
        />
      </div>
      <p
        v-if="
          packs.length &&
          !packs.find((p) => p.key === writer)?.ready
        "
        class="secondary"
      >
        {{ t("settings.installSelected") }}
      </p>
      <div v-if="device" class="setting-field">
        <span>{{ t("settings.computeOn") }}</span>
        <FluidSelect
          :model-value="device.choice"
          :aria-label="t('settings.computeOn')"
          align="end"
          :options="[
            { value: 'auto', label: t('settings.computeAuto') },
            { value: 'cpu', label: t('settings.computeCpu') },
          ]"
          @update:model-value="changeDevice"
        />
      </div>
      <p v-if="device" class="secondary">
        <template v-if="!device.runtime">{{ t("settings.noGpuRuntime") }}</template>
        <template v-else-if="device.choice === 'cpu'">{{ t("settings.gpuUnused") }}</template>
        <template v-else-if="device.runtimes?.includes('metal')">{{ t("settings.metal") }}<template v-if="device.lastOnGpu"> {{ t("settings.lastOnAppleGpu") }}</template></template>
        <template v-else-if="device.freeMib === null && device.gpus?.some((g) => !g.integrated)">{{ t("settings.vulkan", { names: device.gpus.filter((g) => !g.integrated).map((g) => g.name).join(", ") }) }}<template v-if="device.lastOnGpu"> {{ t("settings.lastOnGpu") }}</template></template>
        <template v-else-if="device.freeMib === null">{{ t("settings.noNvidia") }}</template>
        <template v-else>{{ t("settings.nvidia", { free: (device.freeMib / 1024).toFixed(1), needed: (device.neededMib / 1024).toFixed(1) }) }}<template v-if="device.lastOnGpu"> {{ t("settings.lastOnGpu") }}</template></template>
        {{ t("settings.onlyWriting") }}
      </p>
      <p v-if="models.offline" class="notice">
        {{ t("settings.offline") }}
      </p>
      <div v-if="models.reusable" class="confirmation">
        <span>{{ t("settings.reusable", { n: models.reusable.count }) }}</span>
        <button :disabled="!!loading || !!transfer" @click="reuseModels">{{ t("settings.reuse") }}</button>
      </div>
      <div class="model-actions">
        <button
          class="action-button"
          :disabled="models.offline || !!loading || !!transfer || !remaining.length"
          @click="
            confirmAll = true;
            confirm = undefined;
          "
        >
          {{ t("settings.installAll") }}
        </button>
        <button
          class="small-link"
          :disabled="!!loading || !!transfer"
          @click="localModels"
        >
          {{ t("settings.installFromFolder") }}
        </button>
      </div>
      <div v-if="confirmAll" class="confirmation">
        <span
          >{{ t("settings.downloadAll", { n: remaining.length, size: size(pendingBytes) }) }}</span
        ><button @click="install()">{{ t("settings.downloadModels") }}</button
        ><button @click="confirmAll = false">{{ t("common.cancel") }}</button>
      </div>
      <div v-if="transfer" class="transfer" role="status">
        {{ transfer.step }} / {{ transfer.count }} ·
        {{ serverText(packs.find((p) => p.key === transfer?.key)?.title || "") || t("settings.preparing") }}
        · {{ transfer.pct }} %<progress
          :value="transfer.pct"
          max="100"
          :aria-label="t('settings.downloadProgress')"
        ></progress>
      </div>
      <p v-else-if="transferResult" class="secondary" role="status">
        {{ transferResult }}
      </p>
      <div v-for="p in packs" :key="p.key" class="pack">
        <div>
          <strong>{{ serverText(p.title) }}</strong
          ><small
            >{{ size(p.size) }} · {{ p.ready ? t("settings.installed") : p.license }}</small
          >
        </div>
        <button
          v-if="!p.ready && confirm?.key !== p.key"
          :disabled="models.offline || !!loading || !!transfer"
          :title="models.offline ? t('settings.offlineHint') : undefined"
          :aria-label="t('settings.installNamed', { name: serverText(p.title) })"
          @click="
            confirm = p;
            confirmAll = false;
          "
        >
          {{ t("settings.install") }}
        </button>
        <div v-if="confirm?.key === p.key" class="confirmation">
          <span
            >{{ t("settings.downloadOne", { size: size(p.size) }) }}</span
          ><button @click="install(p.key)">{{ t("settings.download") }}</button
          ><button @click="confirm = undefined">{{ t("common.cancel") }}</button>
        </div>
      </div>
    </div>
    <div v-if="tab === 'journal'" class="settings-content">
      <NetworkHistory :log="log" :packs="packs" />
    </div>
    <p
      v-if="loading && !packs.some((p) => p.key === loading)"
      class="secondary"
      role="status"
    >
      {{ t("settings.working") }}
    </p>
    <p v-if="info" class="notice" role="status">{{ info }}</p>
  </section>
</template>
