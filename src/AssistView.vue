<script setup lang="ts">
import ThinkingIndicator from "./ThinkingIndicator.vue";
import { computed, ref, watch } from "vue";
import { ArrowLeft, Check, Copy, NotebookPen, Square, Volume2, VolumeX } from "@lucide/vue";
import type { Assist, AssistLine, Hit } from "./api";
import type { AssistKind } from "./intent";
import { t, serverText } from "./i18n";
import { kokoroReady, speaking, synthesizing, voiceMuted, speakText, stopSpeaking, toggleVoiceMute } from "./speech";

const props = defineProps<{ kind: AssistKind; request: string; draft?: Assist; busy: string; where: string }>();
const emit = defineEmits<{ back: []; source: [hit: Hit, event: MouseEvent]; save: [text: string]; installVoice: [] }>();

const names = computed<Record<AssistKind, string>>(() => ({ summary: t("assist.summary"), todo: t("assist.todo"), notes: t("assist.notes"), advice: t("assist.advice") }));
const done = ref(new Set<number>());
const copied = ref(false);
watch(() => props.draft, () => { done.value = new Set(); copied.value = false; });
const items = computed(() => props.draft?.lines.filter((l) => !l.heading) ?? []);
const toggle = (i: number) => { done.value.has(i) ? done.value.delete(i) : done.value.add(i); };
const badge = (l: AssistLine) =>
  props.kind === "advice" ? t("assist.badgeAdvice") : l.status === "source" ? t("assist.badgeSource") : t("assist.badgeCheck");

function asText() {
  const lines = props.draft?.lines.map((l, i) => {
    if (l.heading) return `\n## ${l.heading}`;
    const source = l.index === null || l.index === undefined ? "" : ` — ${props.draft!.hits[l.index].title}`;
    const box = props.kind === "todo" ? (done.value.has(i) ? "[x] " : "[ ] ") : "";
    return `- ${box}${l.text} (${badge(l).toLowerCase()}${source})`;
  }) ?? [];
  return `${t("assist.draftHead", { kind: names.value[props.kind], request: props.request })}\n${t("assist.draftWarning")}\n\n${lines.join("\n")}`;
}
async function copy() {
  await navigator.clipboard.writeText(asText());
  copied.value = true;
}
const spokenDraft = computed(() =>
  items.value.map((l) => l.text ?? "").filter(Boolean).join(". "),
);
function readDraft() {
  if (!kokoroReady.value) {
    emit("installVoice");
    return;
  }
  if (speaking.value || synthesizing.value) {
    stopSpeaking();
    return;
  }
  void speakText(spokenDraft.value);
}
</script>

<template>
  <main class="reading assist">
    <button class="back" @click="emit('back')"><ArrowLeft aria-hidden="true" />{{ t("app.backToField") }}</button>
    <div class="eyeline">{{ names[kind] }}</div>
    <h1>{{ request }}</h1>
    <ThinkingIndicator v-if="busy" :label="busy" />
    <template v-if="draft">
      <div class="eyeline answer-origin">
        <template v-if="kind === 'advice'">{{ t("assist.originAdvice") }}</template>
        <template v-else>{{ t("assist.originDraft") }}</template>
      </div>
      <p class="quiet">
        {{ t("assist.readIn", { where, passages: draft.read.passages, documents: draft.read.documents }) }}<template v-if="draft.read.chosen === 'recent'">{{ t("assist.mostRecent") }}</template><template v-if="draft.read.passages < draft.read.total">. <strong>{{ t("assist.notRead", { n: draft.read.total - draft.read.passages }) }}</strong></template><template v-else>.</template>
      </p>
      <p v-if="!items.length" class="empty">
        {{ kind === "todo" ? t("assist.noTask") : t("assist.nothing") }}
      </p>
      <div class="assist-lines">
        <template v-for="(l, i) in draft.lines" :key="i">
          <h3 v-if="l.heading">{{ l.heading }}</h3>
          <div v-else class="assist-line" :class="{ done: done.has(i) }">
            <input v-if="kind === 'todo'" type="checkbox" :checked="done.has(i)" :aria-label="t('assist.doneLabel', { text: l.text ?? '' })" @change="toggle(i)" />
            <p>
              {{ l.text }}
              <button v-if="l.index !== null && l.index !== undefined" class="cite" :aria-label="t('app.openSource', { n: l.index + 1 })" :title="draft.hits[l.index].title" @click="emit('source', draft.hits[l.index], $event)">{{ l.index + 1 }}</button>
              <span class="assist-badge" :class="{ ok: kind !== 'advice' && l.status === 'source' }"><Check v-if="kind !== 'advice' && l.status === 'source'" :size="11" aria-hidden="true" />{{ badge(l) }}</span>
              <small v-if="l.warning">{{ serverText(l.warning) }}</small>
            </p>
          </div>
        </template>
      </div>
      <p v-if="items.length && kind !== 'advice'" class="secondary">
        {{ t("assist.sourceExplained") }}
      </p>
      <div v-if="items.length" class="assist-actions">
        <button class="control" @click="readDraft">
          <Square v-if="speaking" :size="13" aria-hidden="true" />
          <Volume2 v-else :size="14" aria-hidden="true" />
          {{
            synthesizing
              ? t("app.voicePreparing")
              : speaking
                ? t("app.stopListening")
                : kokoroReady
                  ? t("app.listenAnswer")
                  : t("app.installVoice")
          }}
        </button>
        <button
          v-if="kokoroReady"
          class="control voice-toggle"
          :class="{ 'is-muted': voiceMuted }"
          :aria-pressed="voiceMuted"
          @click="toggleVoiceMute"
        >
          <VolumeX v-if="voiceMuted" :size="14" aria-hidden="true" />
          <Volume2 v-else :size="14" aria-hidden="true" />
          {{ voiceMuted ? t("app.unmuteVoice") : t("app.muteVoice") }}
        </button>
        <button class="control" @click="copy"><Copy :size="14" aria-hidden="true" />{{ copied ? t("assist.copied") : t("assist.copy") }}</button>
        <button class="control" @click="emit('save', asText())"><NotebookPen :size="14" aria-hidden="true" />{{ t("assist.saveAsNote") }}</button>
      </div>
    </template>
  </main>
</template>

<style scoped>
.assist-lines h3 { margin: 1.4rem 0 .4rem; font-size: 1rem; }
.assist-line { display: flex; gap: .6rem; align-items: flex-start; }
.assist-line p { margin: .45rem 0; }
.assist-line input { margin-top: .75rem; }
.assist-line.done p { opacity: .55; text-decoration: line-through; }
.assist-badge { display: inline-flex; align-items: center; gap: .2rem; margin-left: .4rem; padding: 0 .45rem; border-radius: 6px; font-size: .72rem; white-space: nowrap; background: light-dark(#fff1d6, #3a2f18); color: light-dark(#7a4d00, #f2cd82); }
.assist-badge.ok { background: light-dark(#e3f4e8, #18321f); color: light-dark(#1d6b37, #8fd5a4); }
.assist-line small { display: block; opacity: .75; }
.assist-actions { display: flex; gap: .5rem; margin-top: 1.2rem; }
</style>
