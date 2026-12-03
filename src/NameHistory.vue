<script setup lang="ts">
// Chaque changement de nom, du plus récent au plus ancien, avec son propre bouton pour l'annuler.
import { computed, ref, type Component } from "vue";
import { Check, Pencil, Sparkles, Split, Undo2, Users, X } from "@lucide/vue";
import type { Change } from "./names";
import { t, intlLocale } from "./i18n";

const props = defineProps<{ entries: Change[]; saving: boolean }>();
const emit = defineEmits<{ undo: [Change] }>();
const shown = ref(20);
const kinds: Record<Change["action"], [() => string, Component, (c: Change) => string]> = {
  rename: [() => t("ui.histRename"), Pencil, (c) => t("ui.histRenameText", { old: c.old, new: c.new })],
  yes: [() => t("ui.histYes"), Check, (c) => t("ui.histReplaced", { old: c.old, new: c.new })],
  no: [() => t("ui.histNo"), X, (c) => t("ui.histNoText", { old: c.old, new: c.new })],
  different: [() => t("ui.histDifferent"), Users, (c) => t("ui.histDifferentText", { old: c.old, new: c.new })],
  separate: [() => t("ui.histSeparate"), Split, (c) => t("ui.histSeparateText", { old: c.old, new: c.new })],
  auto: [() => t("ui.histAuto"), Sparkles, (c) => t("ui.histReplaced", { old: c.old, new: c.new })],
};
const when = (at?: number | null) =>
  at ? new Date(at * 1000).toLocaleString(intlLocale.value, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) : t("ui.histBefore");
const visible = computed(() => props.entries.slice(0, shown.value));
</script>
<template>
  <section class="history" :aria-label="t('ui.histTitle')">
    <p v-if="!entries.length" class="empty">{{ t("ui.histEmpty") }}</p>
    <ol v-else v-fluid="{ items: 'li' }">
      <li v-for="c in visible" :key="c.id">
        <span class="mark" aria-hidden="true"><component :is="kinds[c.action][1]" :size="16" /></span>
        <div class="what">
          <strong>{{ kinds[c.action][2](c) }}</strong>
          <small>{{ kinds[c.action][0]() }} · {{ when(c.at) }}<template v-if="c.documents"> · {{ t("ui.histDocs", { n: c.documents }) }}</template></small>
        </div>
        <button
          class="control"
          :disabled="saving || c.locked"
          :title="c.locked ? t('ui.histLocked') : undefined"
          :aria-label="t('ui.histUndo', { what: kinds[c.action][2](c) })"
          @click="emit('undo', c)"
        >
          <Undo2 :size="14" aria-hidden="true" />{{ t("common.cancel") }}
        </button>
      </li>
    </ol>
    <button v-if="entries.length > shown" class="control" @click="shown += 20">{{ t("ui.histOlder", { n: entries.length - shown }) }}</button>
  </section>
</template>
<style scoped>
ol{list-style:none;padding:0;margin:0 0 .8rem;border:1px solid var(--line);border-radius:14px;background:var(--panel);overflow:hidden}
li{display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:.9rem;align-items:center;padding:.75rem 1rem}
li+li{border-top:1px solid var(--line)}
.mark{display:grid;place-items:center;width:34px;height:34px;border:1px solid var(--line);border-radius:10px;color:var(--muted)}
.what{display:grid;gap:2px}
.what strong{font-size:.94rem;font-weight:560;overflow-wrap:anywhere}
.what small{color:var(--muted);font-size:.78rem}
li .control{display:inline-flex;gap:.35rem;align-items:center}
</style>
