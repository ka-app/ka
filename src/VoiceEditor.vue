<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  Check,
  Pencil,
  Tag,
  RefreshCw,
  ArrowUpRight,
  Ban,
  Sparkles,
  UserRound,
  Building2,
  MapPin,
  Folder,
  Briefcase,
  Calendar,
  Banknote,
  AtSign,
  Flag,
  Route,
  X,
} from "@lucide/vue";
import { entityLabels as labels, entityText } from "./entityText";
import { t, errorText } from "./i18n";
import { call, type Doc, type Entity } from "./api";
import FluidSelect from "./FluidSelect.vue";
import StructurePanel from "./StructurePanel.vue";
const props = defineProps<{ doc: Doc; session: string }>();
const emit = defineEmits<{
  changed: [Doc];
  ask: [string, string];
  retry: [string];
}>();
const base = ref(""),
  draft = ref(""),
  editing = ref(false),
  renaming = ref(false),
  title = ref(""),
  selection = ref(""),
  type = ref("PER"),
  confirmRetry = ref(false),
  issue = ref(""),
  busy = ref(false);
const structure = ref<InstanceType<typeof StructurePanel>>();
const area = ref<HTMLTextAreaElement>(),
  titleField = ref<HTMLInputElement>();
const icons = {
  PER: UserRound,
  ORG: Building2,
  LOC: MapPin,
  PROJECT: Folder,
  ROLE: Briefcase,
  DATE: Calendar,
  MONEY: Banknote,
  CONTACT: AtSign,
  EVENT: Flag,
  METHOD: Route,
} as Record<string, typeof Tag>;
const inline = ref<HTMLElement>(),
  editingChip = ref(false);
const parts = computed(() =>
  entityText(
    props.doc.transcript ?? "",
    props.doc.entities,
    props.doc.annotations ?? [],
  ),
);
function readSelection() {
  const range = window.getSelection();
  if (
    !range?.rangeCount ||
    !inline.value?.contains(range.anchorNode) ||
    !inline.value.contains(range.focusNode)
  )
    return;
  const text = range.toString().trim();
  if (text) {
    selection.value = text;
    editingChip.value = false;
  }
}
function chooseChip(entity: Entity) {
  if (
    window.getSelection()?.toString().trim() &&
    inline.value?.contains(window.getSelection()?.anchorNode ?? null)
  )
    return;
  selection.value = entity.name;
  type.value = entity.label;
  editingChip.value = true;
}
const pending = computed(() => props.doc.status === "pending");
const suggested = computed(() => {
  const first = (props.doc.transcript ?? "")
    .trim()
    .split(/[.!?\n]/)[0]
    .split(/\s+/)
    .filter(Boolean);
  return (
    first
      .slice(0, 9)
      .join(" ")
      .replace(/[,;:]$/, "") + (first.length > 9 ? "…" : "")
  );
});
watch(
  () => props.doc.id,
  () => {
    editing.value = false;
    renaming.value = false;
    selection.value = "";
    confirmRetry.value = false;
    issue.value = "";
  },
  { immediate: true },
);
watch(
  () => [props.doc.id, props.doc.transcript],
  () => {
    if (!editing.value) {
      base.value = props.doc.transcript ?? "";
      draft.value = base.value;
    }
  },
  { immediate: true },
);
function mark() {
  editingChip.value = false;
  const el = area.value;
  if (el)
    selection.value = draft.value
      .slice(el.selectionStart, el.selectionEnd)
      .trim();
}
function begin() {
  base.value = props.doc.transcript ?? "";
  draft.value = base.value;
  selection.value = "";
  editingChip.value = false;
  editing.value = true;
  void nextTick(() => area.value?.focus());
}
function cancel() {
  editing.value = false;
  draft.value = props.doc.transcript ?? "";
  base.value = draft.value;
  selection.value = "";
  issue.value = "";
}
function startRename() {
  title.value = props.doc.title;
  renaming.value = true;
  void nextTick(() => titleField.value?.select());
}
async function saveTitle(value: string) {
  busy.value = true;
  issue.value = "";
  try {
    const next = await call<Doc>("voice_rename", {
      session: props.session,
      id: props.doc.id,
      title: value,
    });
    renaming.value = false;
    emit("changed", next);
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
async function save(tag = false) {
  if (busy.value) return;
  busy.value = true;
  issue.value = "";
  try {
    const next = await call<Doc>("voice_edit", {
      session: props.session,
      id: props.doc.id,
      base: base.value,
      text: draft.value,
      ...(tag ? { tag: { name: selection.value, label: type.value } } : {}),
    });
    editing.value = false;
    selection.value = "";
    base.value = next.transcript ?? "";
    draft.value = base.value;
    emit("changed", next);
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
function enter(event: KeyboardEvent) {
  if (!editing.value || event.isComposing || event.shiftKey) return;
  event.preventDefault();
  void save();
}
</script>
<template>
  <div class="voice-editor">
    <form
      v-if="renaming"
      class="rename-form"
      @submit.prevent="saveTitle(title)"
    >
      <input
        ref="titleField"
        v-model="title"
        :aria-label="t('voice.title')"
        maxlength="160"
        required
        @keydown.esc.stop.prevent="renaming = false"
      /><button class="control" :disabled="busy"><Check aria-hidden="true" />{{ t("voice.confirm") }}</button
      ><button type="button" class="plain-action" @click="renaming = false">
        {{ t("common.cancel") }}
      </button>
    </form>
    <div v-else class="voice-heading">
      <h2>{{ doc.title }}</h2>
      <button
        class="icon-action"
        :title="t('voice.rename')"
        :aria-label="t('voice.rename')"
        @click="startRename"
      >
        <Pencil aria-hidden="true" />
      </button>
    </div>
    <slot />
    <template v-if="!pending">
      <section class="transcript-card">
        <header>
          <h3>{{ t("voice.transcript") }}</h3>
          <span v-if="!editing" class="edit-controls"
            ><button
              v-if="doc.transcript?.trim()"
              class="control"
              :disabled="busy || structure?.running"
              @click="structure?.run()"
            >
              <Sparkles aria-hidden="true" />{{ structure?.running ? t("voice.structuring") : t("voice.structureAI") }}</button
            ><button class="control" @click="begin">
              <Pencil aria-hidden="true" />{{ t("common.edit") }}
            </button></span
          ><span v-else class="edit-controls"
            ><button class="plain-action" @click="cancel" :disabled="busy">
              {{ t("common.cancel") }}</button
            ><button class="control" @click="save()" :disabled="busy">
              <Check aria-hidden="true" />{{ t("common.save") }}
            </button></span
          >
        </header>
        <div
          v-if="!editing"
          ref="inline"
          class="transcript-text"
          :aria-label="t('voice.fullTranscript')"
          @dblclick="begin"
          @pointerup="readSelection"
          @keyup="readSelection"
        >
          <template v-for="(part, i) in parts" :key="i"
            ><button
              v-if="part.entity"
              type="button"
              class="entity-pill"
              :data-kind="part.entity.label"
              :aria-label="t('voice.chipLabel', { text: part.text, type: labels[part.entity.label] ?? '' })"
              @click="chooseChip(part.entity)"
              @dblclick.stop
            >
              <component
                :is="icons[part.entity.label] ?? Tag"
                aria-hidden="true"
              />{{ part.text }}</button
            ><template v-else>{{ part.text }}</template></template
          ><span v-if="!doc.transcript?.trim()" class="secondary"
            >{{ t("voice.none") }}</span
          >
        </div>
        <textarea
          v-else
          class="full-transcript"
          ref="area"
          v-model="draft"
          :aria-label="t('voice.fullTranscript')"
          :readonly="!editing"
          :placeholder="
            editing ? t('voice.typePlaceholder') : t('voice.none')
          "
          @dblclick="!editing && begin()"
          @select="mark"
          @keyup="mark"
          @pointerup="mark"
          @keydown.enter="enter"
          @keydown.esc.stop.prevent="cancel"
        />
        <div class="edit-hint">
          {{
            editing
              ? t("voice.hintEditing")
              : t("voice.hintReading")
          }}
        </div>
        <div v-if="selection" class="annotation-bar">
          <template v-if="editingChip"
            ><div class="classify-heading">
              <strong>{{ selection }}</strong
              ><button
                :aria-label="t('voice.closeType')"
                @click="selection = ''"
              >
                <X aria-hidden="true" />
              </button>
            </div>
            <div class="type-options">
              <button
                v-for="(label, key) in labels"
                :key="key"
                :data-kind="key"
                class="entity-pill"
                :aria-pressed="type === key"
                @click="
                  type = String(key);
                  save(true);
                "
                :disabled="busy"
              >
                {{ label }}
              </button>
              <button
                type="button"
                class="entity-pill ignore-pill"
                @click="
                  type = 'NONE';
                  save(true);
                "
                :disabled="busy"
              >
                <Ban :size="13" aria-hidden="true" />{{ t("voice.notAnEntity") }}
              </button>
            </div></template
          >
          <template v-else
            ><Tag aria-hidden="true" /><strong>{{ selection }}</strong
            ><FluidSelect
              v-model="type"
              :aria-label="t('ui.entityType')"
              :options="Object.entries(labels).map(([value, label]) => ({ value, label }))"
            /><button class="control" :disabled="busy" @click="save(true)">
              {{ t("voice.tagSelection") }}
            </button></template
          >
        </div>
      </section>
      <StructurePanel ref="structure" :doc="doc" :session="session" kind="audio" @changed="emit('changed', $event)" />
      <div
        v-if="suggested && suggested !== doc.title && !editing"
        class="title-suggestion"
      >
        <span>{{ t("voice.suggestedTitle") }}</span
        ><button
          @click="saveTitle(suggested)"
          :disabled="busy"
          :title="t('voice.renameTo', { name: suggested })"
        >
          {{ suggested }} <ArrowUpRight aria-hidden="true" />
        </button>
      </div>
      <div class="audio-actions">
        <button
          :disabled="busy || editing"
          @click="doc.edited ? (confirmRetry = true) : emit('retry', doc.id)"
        >
          <RefreshCw aria-hidden="true" />{{ t("voice.retranscribe") }}</button
        ><button
          v-if="doc.transcript?.trim()"
          :disabled="editing"
          @click="emit('ask', doc.transcript, doc.id)"
        >
          {{ t("voice.askIt") }} <ArrowUpRight aria-hidden="true" />
        </button>
      </div>
      <div v-if="confirmRetry" class="confirmation">
        <p>{{ t("voice.retryWarning") }}</p>
        <button
          @click="
            confirmRetry = false;
            emit('retry', doc.id);
          "
        >
          {{ t("voice.retryConfirm") }}</button
        ><button @click="confirmRetry = false">{{ t("voice.keepFixes") }}</button>
      </div>
    </template>
    <p v-if="issue" role="alert" class="notice">{{ issue }}</p>
  </div>
</template>
<style scoped>
.ignore-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border-style: dashed;
  opacity: 0.85;
}
.ignore-pill:hover {
  opacity: 1;
}
.structure-panel {
  margin: 14px 0;
  padding: 16px 18px;
  border-radius: 13px;
  border: 1px solid light-dark(#dcdce2, #383838);
  background: light-dark(#f8f8fa, #19191b);
  display: grid;
  gap: 14px;
}
.structure-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.structure-head h3,
.structure-block h4 {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 14px;
  font-weight: 560;
}
.structure-block {
  display: grid;
  gap: 10px;
}
.structure-text {
  width: 100%;
  min-height: 96px;
  max-height: 260px;
  padding: 12px 14px;
  border-radius: 10px;
  border: 1px solid light-dark(#cfcfd4, #3d3d3d);
  background: light-dark(#ffffff, #121212);
  color: inherit;
  font: inherit;
  font-size: 14px;
  line-height: 1.6;
  resize: vertical;
}
.structure-actions {
  display: flex;
  justify-content: flex-end;
}
.extracted-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 10px;
  border: 1px solid light-dark(#e2e2e5, #323236);
  background: light-dark(#ffffff, #141416);
}
.extracted-row.done {
  opacity: 0.65;
}
.rel-name {
  flex: 1 1 130px;
  min-width: 110px;
  padding: 6px 10px;
  border-radius: 7px;
  border: 1px solid light-dark(#d4d4da, #3b3b40);
  background: light-dark(#fafafa, #1c1c20);
  color: inherit;
  font: inherit;
  font-size: 13px;
}
.small-icon {
  width: 30px;
  height: 30px;
}
.added-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 12px;
  color: light-dark(#247a49, #7fd8a4);
  font-weight: 520;
}
</style>
