<script setup lang="ts">
// Panneau partagé d'extraction IA (vocaux ET notes) : met le texte au propre et extrait
// groupes, membres en lot, hiérarchies, historiques (« ancien ») et « Moi », prêts à valider en 1 clic.
import { computed, ref, watch } from "vue";
import { ArrowLeftRight, Check, Link2, Sparkles, X } from "@lucide/vue";
import { call, type Doc } from "./api";
import { QUICK_RELATIONS, verb } from "./relations";
import { t, errorText } from "./i18n";
import FluidSelect from "./FluidSelect.vue";

export type ExtractedRelation = {
  source: string;
  source_kind: string;
  relation: string;
  target: string;
  target_kind: string;
  selected?: boolean;
  added?: boolean;
};

const props = defineProps<{
  doc: Doc;
  session: string;
  /** Pour les notes, on applique via note_edit ; pour les vocaux, via voice_edit. */
  kind: "audio" | "note";
}>();
const emit = defineEmits<{ changed: [Doc] }>();

const open = ref(false),
  running = ref(false),
  busy = ref(false),
  cleaned = ref(""),
  extracted = ref<ExtractedRelation[]>([]),
  issue = ref("");

watch(
  () => props.doc.id,
  () => {
    open.value = false;
    cleaned.value = "";
    extracted.value = [];
    issue.value = "";
  },
);

function relationOptions(current: string) {
  const baseKeys: string[] = [...QUICK_RELATIONS, "based", "uses", "fournisseur"];
  if (current && !baseKeys.includes(current)) baseKeys.unshift(current);
  return baseKeys.map((value) => ({ value, label: verb(value) }));
}

const pendingSelected = computed(() => extracted.value.filter((r) => !r.added && r.selected !== false));

async function run() {
  if (running.value || busy.value) return;
  running.value = true;
  issue.value = "";
  try {
    const res = await call<{ clean: string; relations: ExtractedRelation[] }>("voice_structure", {
      session: props.session,
      id: props.doc.id,
    });
    cleaned.value = (res.clean ?? "").trim();
    extracted.value = (res.relations ?? []).map((r) => ({ ...r, selected: true, added: false }));
    open.value = true;
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    running.value = false;
  }
}

async function applyCleaned() {
  if (!cleaned.value.trim() || busy.value) return;
  busy.value = true;
  issue.value = "";
  try {
    const next =
      props.kind === "audio"
        ? await call<Doc>("voice_edit", {
            session: props.session,
            id: props.doc.id,
            base: props.doc.transcript ?? "",
            text: cleaned.value.trim(),
          })
        : await call<Doc>("note_edit", {
            session: props.session,
            id: props.doc.id,
            title: props.doc.title,
            body: cleaned.value.trim(),
            base: props.doc.body ?? "",
            baseTitle: props.doc.title,
          });
    cleaned.value = "";
    emit("changed", next);
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function swap(r: ExtractedRelation) {
  [r.source, r.target] = [r.target, r.source];
  [r.source_kind, r.target_kind] = [r.target_kind, r.source_kind];
}

async function addOne(r: ExtractedRelation, reload = true) {
  if (busy.value || r.added || !r.source.trim() || !r.target.trim() || !r.relation.trim()) return;
  busy.value = true;
  issue.value = "";
  try {
    await call("graph_link_named", {
      session: props.session,
      docId: props.doc.id,
      source: r.source.trim(),
      sourceKind: r.source_kind,
      target: r.target.trim(),
      targetKind: r.target_kind,
      kind: r.relation.trim(),
    });
    r.added = true;
    if (reload) {
      const next = await call<Doc>("document", { session: props.session, id: props.doc.id });
      emit("changed", next);
    }
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function addSelected() {
  const list = [...pendingSelected.value];
  if (!list.length) return;
  for (const r of list) {
    await addOne(r, false);
  }
  try {
    const next = await call<Doc>("document", { session: props.session, id: props.doc.id });
    emit("changed", next);
  } catch (e) {
    issue.value = errorText(e);
  }
}

defineExpose({ run, running });
</script>

<template>
  <p v-if="issue && !open" role="alert" class="notice">{{ issue }}</p>
  <section v-if="open" class="structure-panel">
    <header class="structure-head">
      <h3><Sparkles :size="15" aria-hidden="true" />{{ t("voice.structureAI") }}</h3>
      <button type="button" class="icon-action small-icon" :aria-label="t('common.close')" @click="open = false">
        <X :size="14" aria-hidden="true" />
      </button>
    </header>
    <p v-if="issue" role="alert" class="notice">{{ issue }}</p>
    <div v-if="cleaned" class="structure-block">
      <h4>{{ t("voice.structuredText") }}</h4>
      <textarea v-model="cleaned" class="structure-text" rows="4" />
      <div class="structure-actions">
        <button type="button" class="control" :disabled="busy" @click="applyCleaned">
          <Check :size="14" aria-hidden="true" />{{ t("voice.applyCleaned") }}
        </button>
      </div>
    </div>
    <div class="structure-block">
      <div class="structure-head">
        <h4>{{ t("voice.extractedLinks") }} <small v-if="extracted.length">({{ extracted.length }})</small></h4>
        <button
          v-if="pendingSelected.length"
          type="button"
          class="control"
          :disabled="busy"
          @click="addSelected"
        >
          <Link2 :size="14" aria-hidden="true" />{{ t("voice.addAllLinks") }} ({{ pendingSelected.length }})
        </button>
      </div>
      <p v-if="!extracted.length" class="secondary">{{ t("voice.noExtractedLinks") }}</p>
      <div v-for="(r, idx) in extracted" :key="idx" class="extracted-row" :class="{ done: r.added, former: r.relation === 'ancien' }">
        <input v-if="!r.added" v-model="r.selected" type="checkbox" class="rel-check" />
        <input v-model="r.source" class="rel-name" :disabled="r.added" />
        <FluidSelect
          v-model="r.relation"
          :disabled="r.added"
          :aria-label="t('graphPage.linkKind')"
          :options="relationOptions(r.relation)"
        />
        <input v-model="r.target" class="rel-name" :disabled="r.added" />
        <button
          v-if="!r.added"
          type="button"
          class="icon-action small-icon"
          :title="t('voice.swapDirection')"
          :aria-label="t('voice.swapDirection')"
          @click="swap(r)"
        >
          <ArrowLeftRight :size="13" aria-hidden="true" />
        </button>
        <button
          v-if="!r.added"
          type="button"
          class="control"
          :disabled="busy"
          @click="addOne(r)"
        >
          <Link2 :size="13" aria-hidden="true" />{{ t("voice.addLink") }}
        </button>
        <span v-else class="added-badge"><Check :size="13" aria-hidden="true" />{{ t("voice.linkAdded") }}</span>
        <button
          v-if="!r.added"
          type="button"
          class="plain-action"
          :aria-label="t('common.delete')"
          @click="extracted.splice(idx, 1)"
        >
          <X :size="13" aria-hidden="true" />
        </button>
      </div>
    </div>
  </section>
</template>

<style scoped>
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
  flex-wrap: wrap;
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
.structure-block h4 small {
  color: var(--muted);
  font-weight: 400;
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
.extracted-row.former {
  border-style: dashed;
}
.extracted-row.done {
  opacity: 0.65;
}
.rel-check {
  flex: none;
  accent-color: var(--accent);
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
