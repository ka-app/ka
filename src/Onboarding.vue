<script setup lang="ts">
// Le premier lancement : bienvenue, profil de réponse, premier dépôt, première question avec un refus.
// Le guide ne fait rien lui-même sur le coffre : il demande à l’application d’ajouter, d’importer ou de demander,
// pour suivre exactement le même chemin qu’une saisie ordinaire.
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { Check, FileUp, NotebookPen, Sparkles, X } from "@lucide/vue";
import { call, size, type Item, type Pack } from "./api";
import { downloadPacks, transfer, transferRevision } from "./downloads";
import { t, errorText, serverText, locale, locales, setLocale, type Locale } from "./i18n";
import FluidSelect from "./FluidSelect.vue";

const props = defineProps<{ session: string; items: Item[]; answered: number; lastAnswer?: "found" | "missing" }>();
const finished = ref(false);
const emit = defineEmits<{ close: []; pick: []; note: [string]; ask: [string] }>();

const total = 4;
const step = ref(0);
// Le profil de la machine choisi à l'écran de premier lancement fixe déjà le modèle de rédaction :
// l'étape « profil » du guide est alors sautée, pour ne pas poser deux fois la même question.
const profileChosen = ref(false);
const shownTotal = computed(() => (profileChosen.value ? total - 1 : total));
const position = computed(() => (profileChosen.value && step.value >= 2 ? step.value : step.value + 1));
onMounted(async () => {
  try {
    profileChosen.value = (await call<{ saved: boolean }>("machine")).saved === true;
  } catch {
    // Sans réponse du cœur, le guide garde toutes ses étapes.
  }
});
// Pendant la première question, le guide se replie dans un coin pour laisser lire la réponse.
const folded = ref(false);
const heading = ref<HTMLElement>();
const problem = ref("");

watch(step, async () => {
  problem.value = "";
  await nextTick();
  heading.value?.focus();
});
onMounted(() => heading.value?.focus());

// Étape 2 : profil et modèles.
const writer = ref("gemma"),
  packs = ref<Pack[]>([]),
  offline = ref(false);
const profiles = computed(() => [
  { key: "gemma", name: t("guide.profileDefault"), note: t("guide.profileDefaultNote") },
  { key: "writer", name: t("guide.profileLight"), note: t("guide.profileLightNote") },
  { key: "writer_large", name: t("guide.profileLarge"), note: t("guide.profileLargeNote") },
]);
const writers = ["gemma", "writer", "writer_large"];
// Les autres rédacteurs ne sont pas nécessaires : seul celui choisi compte.
const missing = computed(() => packs.value.filter((p) => !p.ready && (!writers.includes(p.key) || p.key === writer.value)));
async function loadModels() {
  try {
    const args = { session: props.session };
    [packs.value, writer.value] = await Promise.all([call<Pack[]>("packs", args), call<string>("writer_get", args)]);
    offline.value = (await call<{ offline: boolean }>("models_context", args)).offline;
  } catch (e) {
    problem.value = errorText(e);
  }
}
async function chooseWriter(key: string) {
  try {
    writer.value = await call<string>("writer_set", { session: props.session, model: key });
  } catch (e) {
    problem.value = errorText(e);
  }
}
async function download() {
  problem.value = "";
  const others = missing.value.some((p) => !writers.includes(p.key));
  if (others) await downloadPacks();
  await loadModels();
  if (missing.value.some((p) => p.key === writer.value)) await downloadPacks(writer.value);
}
watch(transferRevision, loadModels);
const downloadingName = computed(() => serverText(packs.value.find((p) => p.key === transfer.value?.key)?.title ?? ""));

// Étape 3 : le premier dépôt, suivi jusqu’à ce que Ka l’ait lu.
const known = ref(new Set<string>());
const added = ref<string>();
const usedSample = ref(false);
const writing = ref(false),
  draft = ref("");
const deposit = computed(() => props.items.find((i) => i.id === added.value));
watch(
  () => props.items,
  (items) => {
    if (step.value !== 2 || added.value) return;
    const fresh = items.filter((i) => !known.value.has(i.id)).sort((a, b) => b.created - a.created)[0];
    if (fresh) added.value = fresh.id;
  },
);
watch(step, (n) => {
  if (n === 2 && !added.value) known.value = new Set(props.items.map((i) => i.id));
});
function addSample() {
  usedSample.value = true;
  emit("note", t("guide.sampleText"));
}
function saveNote() {
  const text = draft.value.trim();
  if (!text) return;
  usedSample.value = false;
  emit("note", text);
  draft.value = "";
  writing.value = false;
}

// Étape 4 : deux questions, l’une trouvée, l’autre refusée.
const own = ref("");
const asked = ref<"found" | "missing">();
const found = computed(() => (usedSample.value ? t("guide.askFound") : ""));
const refused = computed(() => (usedSample.value ? t("guide.askMissing") : t("guide.askMissingGeneric")));
function ask(question: string, kind: "found" | "missing") {
  if (!question.trim()) return;
  asked.value = kind;
  askedAt.value = props.answered;
  tried.value.add(kind);
  folded.value = true;
  emit("ask", question.trim());
}
const tried = ref(new Set<string>());
const askedAt = ref(0);
const answered = computed(() => props.answered > askedAt.value);
// Ce que Ka a vraiment fait compte plus que la question choisie : sans modèle, même la première peut être refusée.
const after = computed(() => ((props.lastAnswer ?? asked.value) === "missing" ? t("guide.afterMissing") : t("guide.afterFound")));

function next() {
  if (step.value === 0) void loadModels();
  if (step.value === 0 && profileChosen.value) step.value = 2;
  else if (step.value < total - 1) step.value++;
  else finish();
}
function back() {
  step.value = step.value === 2 && profileChosen.value ? 0 : step.value - 1;
}
function finish() {
  emit("close");
}
function key(e: KeyboardEvent) {
  if (e.key === "Escape" && !folded.value) {
    e.stopPropagation();
    finish();
  }
}
</script>

<template>
  <aside v-if="folded" class="guide-coach" role="region" :aria-label="t('guide.label')">
    <p class="guide-count">{{ t("guide.step", { n: shownTotal, total: shownTotal }) }}</p>
    <p role="status">{{ answered ? after : "" }}</p>
    <div class="guide-actions">
      <button v-if="answered && !tried.has('missing')" class="primary" @click="ask(refused, 'missing')">
        {{ t("guide.tryMissing") }}
      </button>
      <button v-else-if="answered && found && !tried.has('found')" class="primary" @click="ask(found, 'found')">
        {{ t("guide.tryFound") }}
      </button>
      <button v-else-if="answered" class="primary" @click="folded = false; step = total - 1; finished = true">
        {{ t("guide.next") }}
      </button>
      <button class="small-link" @click="finish">{{ t("guide.skip") }}</button>
    </div>
  </aside>
  <div v-else class="veil centered" @keydown="key">
    <section class="sheet guide" role="dialog" aria-modal="true" aria-labelledby="guide-title" :aria-describedby="'guide-intro'">
      <div class="guide-head">
        <p class="guide-count">{{ t("guide.step", { n: position, total: shownTotal }) }}</p>
        <button class="quiet-close" :aria-label="t('guide.skip')" :title="t('guide.skip')" @click="finish">
          <X :size="16" aria-hidden="true" />
        </button>
      </div>
      <ol class="guide-dots" aria-hidden="true">
        <li v-for="n in shownTotal" :key="n" :class="{ on: n <= position }"></li>
      </ol>

      <template v-if="step === 0">
        <h2 id="guide-title" ref="heading" tabindex="-1">{{ t("guide.welcomeTitle") }}</h2>
        <p id="guide-intro">{{ t("guide.welcomeIntro") }}</p>
        <ul class="guide-points">
          <li>{{ t("guide.welcomeLocal") }}</li>
          <li>{{ t("guide.welcomeSources") }}</li>
          <li>{{ t("guide.welcomeRefusal") }}</li>
        </ul>
        <div class="setting-field">
          <span>{{ t("guide.welcomeLanguage") }}</span>
          <FluidSelect
            :model-value="locale"
            :aria-label="t('guide.welcomeLanguage')"
            align="end"
            :options="locales.map((l) => ({ value: l.code, label: l.name, lang: l.code }))"
            @update:model-value="(v) => setLocale(v as Locale)"
          />
        </div>
      </template>

      <template v-else-if="step === 1">
        <h2 id="guide-title" ref="heading" tabindex="-1">{{ t("guide.profileTitle") }}</h2>
        <p id="guide-intro">{{ t("guide.profileIntro") }}</p>
        <fieldset class="guide-choices">
          <legend class="visually-hidden">{{ t("guide.profileTitle") }}</legend>
          <label v-for="p in profiles" :key="p.key" :class="{ chosen: writer === p.key }">
            <input type="radio" name="guide-writer" :value="p.key" :checked="writer === p.key" @change="chooseWriter(p.key)" />
            <span
              ><strong>{{ p.name }}</strong><small>{{ p.note }}</small></span
            >
          </label>
        </fieldset>
        <div role="status" class="guide-status">
          <p v-if="transfer">
            {{ t("guide.downloading", { name: downloadingName || "…", pct: transfer.pct }) }}
            <progress :value="transfer.pct" max="100" :aria-label="t('settings.downloadProgress')"></progress>
            <small>{{ t("guide.downloadingNote") }}</small>
          </p>
          <p v-else-if="packs.length && !missing.length"><Check :size="14" aria-hidden="true" /> {{ t("guide.modelsReady") }}</p>
          <p v-else-if="offline">{{ t("guide.modelsOffline") }}</p>
          <p v-else-if="missing.length">
            {{ t("guide.modelsMissing", { n: missing.length, size: size(missing.reduce((n, p) => n + p.size, 0)) }) }}
          </p>
        </div>
        <button v-if="!transfer && missing.length && !offline" class="control" @click="download">{{ t("guide.download") }}</button>
      </template>

      <template v-else-if="step === 2">
        <h2 id="guide-title" ref="heading" tabindex="-1">{{ t("guide.depositTitle") }}</h2>
        <p id="guide-intro">{{ t("guide.depositIntro") }}</p>
        <div v-if="!added" class="guide-options">
          <button class="control" @click="emit('pick')"><FileUp :size="15" aria-hidden="true" /> {{ t("guide.addFile") }}</button>
          <button class="control" :aria-expanded="writing" @click="writing = !writing">
            <NotebookPen :size="15" aria-hidden="true" /> {{ t("guide.writeNote") }}
          </button>
          <button class="control" @click="addSample"><Sparkles :size="15" aria-hidden="true" /> {{ t("guide.sample") }}</button>
        </div>
        <form v-if="writing && !added" class="guide-note" @submit.prevent="saveNote">
          <label for="guide-note" class="visually-hidden">{{ t("guide.writeNote") }}</label>
          <textarea id="guide-note" v-model="draft" rows="3" :placeholder="t('guide.notePlaceholder')"></textarea>
          <button class="primary" :disabled="!draft.trim()">{{ t("guide.saveNote") }}</button>
        </form>
        <p v-if="deposit" class="guide-status" role="status">
          <template v-if="deposit.status === 'ready'"><Check :size="14" aria-hidden="true" /> {{ t("guide.read", { title: deposit.title }) }}</template>
          <template v-else-if="deposit.error">{{ t("guide.readFailed", { title: deposit.title }) }} {{ serverText(deposit.error) }}</template>
          <template v-else>{{ t("guide.reading", { title: deposit.title }) }}</template>
        </p>
      </template>

      <template v-else-if="step === 3 && !finished">
        <h2 id="guide-title" ref="heading" tabindex="-1">{{ t("guide.askTitle") }}</h2>
        <p id="guide-intro">{{ t("guide.askIntro") }}</p>
        <div class="guide-options column">
          <button v-if="found" class="control" @click="ask(found, 'found')">{{ found }}</button>
          <form v-else class="guide-own" @submit.prevent="ask(own, 'found')">
            <label for="guide-own">{{ t("guide.askOwn") }}</label>
            <span
              ><input id="guide-own" v-model="own" :placeholder="t('guide.askOwnPlaceholder')" /><button class="control" :disabled="!own.trim()">
                {{ t("guide.askWith") }}
              </button></span
            >
          </form>
          <button class="control" @click="ask(refused, 'missing')">{{ refused }}</button>
        </div>
      </template>

      <template v-else>
        <h2 id="guide-title" ref="heading" tabindex="-1">{{ t("guide.doneTitle") }}</h2>
        <p id="guide-intro">{{ t("guide.doneIntro") }}</p>
      </template>

      <p v-if="problem" class="notice" role="alert">{{ problem }}</p>
      <div class="guide-actions">
        <button v-if="step > 0 && !finished" class="small-link" @click="back">{{ t("guide.back") }}</button>
        <button v-if="!finished" class="small-link" @click="finish">{{ t("guide.skip") }}</button>
        <button class="primary" @click="finished ? finish() : next()">
          {{
            finished
              ? t("guide.finish")
              : step === 1 && transfer
                ? t("guide.later")
                : step === 2 && deposit && deposit.status !== "ready" && !deposit.error
                  ? t("guide.later")
                  : t("guide.next")
          }}
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.guide-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.guide h2 {
  margin: 10px 0 8px;
  outline: none;
}
.guide-count {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
}
.guide-dots {
  display: flex;
  gap: 5px;
  list-style: none;
  padding: 0;
  margin: 10px 0 4px;
}
.guide-dots li {
  height: 3px;
  flex: 1;
  border-radius: 2px;
  background: var(--line);
}
.guide-dots li.on {
  background: var(--accent);
}
.guide-points {
  padding-left: 18px;
  line-height: 1.55;
}
.guide-points li + li {
  margin-top: 6px;
}
.guide-choices {
  border: 0;
  padding: 0;
  margin: 12px 0;
  display: grid;
  gap: 8px;
}
.guide-choices label {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  cursor: pointer;
}
.guide-choices label.chosen {
  border-color: var(--accent);
}
.guide-choices label:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.guide-choices span {
  display: grid;
  gap: 2px;
}
.guide-choices small,
.guide-status small {
  color: var(--muted);
  font-size: 12.5px;
}
.guide-status p,
p.guide-status {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
  margin: 8px 0;
}
.guide-status progress {
  width: 100%;
}
.guide-options {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 12px 0;
}
.guide-options.column {
  flex-direction: column;
  align-items: stretch;
}
.guide-options .control {
  display: inline-flex;
  gap: 7px;
  align-items: center;
}
.guide-note,
.guide-own {
  display: grid;
  gap: 8px;
}
.guide-note textarea,
.guide-own input {
  width: 100%;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--bg);
  padding: 9px 11px;
  resize: vertical;
}
.guide-own span {
  display: flex;
  gap: 8px;
}
.guide-actions {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  gap: 14px;
  margin-top: 18px;
}
.guide-actions .small-link:first-child {
  margin-right: auto;
}
.guide-coach {
  position: fixed;
  right: 20px;
  bottom: calc(var(--dock-height, 90px) + 16px);
  width: min(340px, calc(100vw - 40px));
  z-index: 6;
  background: var(--panel);
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 14px 16px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.25);
}
.guide-coach p {
  margin: 0 0 8px;
  line-height: 1.5;
}
.guide-coach p:empty {
  display: none;
}
.guide-coach .guide-actions {
  margin-top: 6px;
  justify-content: space-between;
}
.quiet-close {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 7px;
  color: var(--muted);
}
.quiet-close:hover {
  color: inherit;
  background: var(--line);
}
</style>
