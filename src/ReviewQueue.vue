<script setup lang="ts">
// Une file à trancher au clavier : une carte active, O pour oui, N pour non, S pour la source,
// J et K (ou les flèches) pour passer d'une carte à l'autre, Z pour annuler.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ArrowUpRight, Check, Keyboard, Link2, X } from "@lucide/vue";
import { verb } from "./relations";
import type { Row } from "./review";
import { t } from "./i18n";
import FluidSelect from "./FluidSelect.vue";

const props = defineProps<{ rows: Row[]; saving: boolean; active: boolean; empty: string; page?: number }>();
const emit = defineEmits<{
  decide: [Row, "confirmé" | "rejeté"];
  undo: [];
  source: [string, number?];
  entity: [string];
}>();
const PAGE = props.page ?? 12;
const cursor = ref(0),
  shown = ref(PAGE),
  list = ref<HTMLElement>(),
  help = ref(false);
const visible = computed(() => props.rows.slice(0, shown.value));
// La carte active reste à la même place : après une décision, la suivante prend sa position.
watch(
  () => props.rows.length,
  (n) => {
    if (cursor.value >= n) cursor.value = Math.max(0, n - 1);
  },
);
function focusCard(i: number) {
  if (!props.rows.length) return;
  cursor.value = Math.max(0, Math.min(props.rows.length - 1, i));
  if (cursor.value >= shown.value) shown.value = cursor.value + PAGE;
  void nextTick(() => {
    const card = list.value?.querySelectorAll<HTMLElement>("article")[cursor.value];
    card?.scrollIntoView({ block: "nearest", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  });
}
const yes = (r: Row) => t(r.type === "rapprochement" ? "queue.link" : "common.confirm");
const no = (r: Row) => t(r.type === "rapprochement" ? "queue.dismiss" : "evidence.reject");
const blocked = (r: Row) => props.saving || (r.type === "fait" && !r.source);
function decide(r: Row, state: "confirmé" | "rejeté", i: number) {
  if (blocked(r) && state === "confirmé") return;
  cursor.value = i;
  emit("decide", r, state);
}
function key(ev: KeyboardEvent) {
  if (!props.active || ev.altKey || ev.metaKey) return;
  const target = ev.target as HTMLElement | null;
  if (target?.closest("input, textarea, select, [contenteditable=true]")) return;
  const row = props.rows[cursor.value];
  const k = ev.key.toLowerCase();
  if (k === "z") emit("undo");
  else if (ev.ctrlKey) return;
  else if (k === "j" || ev.key === "ArrowDown") focusCard(cursor.value + 1);
  else if (k === "k" || ev.key === "ArrowUp") focusCard(cursor.value - 1);
  else if (row && (k === "o" || k === "y")) decide(row, "confirmé", cursor.value);
  else if (row && (k === "n" || k === "x")) decide(row, "rejeté", cursor.value);
  else if (row && k === "s" && row.source) emit("source", row.source.item, row.source.cid);
  else if (k === "?") help.value = !help.value;
  else return;
  ev.preventDefault();
}
onMounted(() => window.addEventListener("keydown", key));
onBeforeUnmount(() => window.removeEventListener("keydown", key));
</script>
<template>
  <div class="queue">
    <p v-if="!rows.length" class="empty">{{ empty }}</p>
    <template v-else>
      <p class="keys">
        <button class="small-link" :aria-expanded="help" @click="help = !help"><Keyboard :size="14" aria-hidden="true" />{{ t("queue.keyboard") }}</button>
        <span v-if="help">
          <kbd>{{ t("queue.yesKey") }}</kbd> {{ t("queue.yes") }} · <kbd>N</kbd> {{ t("queue.no") }} · <kbd>S</kbd> {{ t("queue.source") }} · <kbd>J</kbd>/<kbd>K</kbd> {{ t("queue.nextPrev") }} · <kbd>Z</kbd> {{ t("queue.undo") }}
        </span>
      </p>
      <div ref="list" class="cards">
        <article
          v-for="(row, i) in visible"
          :key="row.key"
          :class="{ current: active && i === cursor }"
          :aria-current="active && i === cursor ? 'true' : undefined"
          @click="cursor = i"
        >
          <small>{{ row.heading }}</small>
          <h2 v-if="row.type === 'rapprochement' && row.ends && row.choice">
            <button class="name-link" @click.stop="emit('entity', row.ends[0].id)">{{ row.ends[0].label }}</button>
            <FluidSelect
              v-model="row.choice.value"
              :aria-label="t('queue.relationBetween', { a: row.ends[0].label, b: row.ends[1].label })"
              :options="row.choice.options.map((k) => ({ value: k, label: verb(k) }))"
            />
            <button class="name-link" @click.stop="emit('entity', row.ends[1].id)">{{ row.ends[1].label }}</button>
          </h2>
          <h2 v-else-if="row.type === 'lien' && row.ends">
            <button class="name-link" @click.stop="emit('entity', row.ends[0].id)">{{ row.ends[0].label }}</button>
            {{ row.claim.slice(row.ends[0].label.length, row.claim.length - row.ends[1].label.length) }}
            <button class="name-link" @click.stop="emit('entity', row.ends[1].id)">{{ row.ends[1].label }}</button>
          </h2>
          <h2 v-else>{{ row.claim }}</h2>
          <blockquote v-if="row.quote">{{ row.quote }}</blockquote>
          <div class="actions">
            <button class="control yes" :disabled="blocked(row)" @click.stop="decide(row, 'confirmé', i)">
              <Link2 v-if="row.type === 'rapprochement'" :size="14" /><Check v-else :size="14" />{{ yes(row) }}
            </button>
            <button class="control" :disabled="saving" @click.stop="decide(row, 'rejeté', i)"><X :size="14" />{{ no(row) }}</button>
            <button v-if="row.source" class="source-jump" @click.stop="emit('source', row.source.item, row.source.cid)">
              {{ t("tasks.seeSource") }} <ArrowUpRight aria-hidden="true" />
            </button>
            <small v-else-if="row.type !== 'rapprochement'">{{ t("evidence.recheck") }}</small>
          </div>
        </article>
      </div>
      <button v-if="rows.length > shown" class="control" @click="shown += PAGE">{{ t("names.showMore", { n: rows.length - shown }) }}</button>
    </template>
  </div>
</template>
<style scoped>
.keys { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; margin: .2rem 0 0; font-size: .8rem; color: var(--muted); }
.keys .small-link { display: inline-flex; gap: .35rem; align-items: center; margin: 0; }
kbd { display: inline-block; min-width: 1.4em; padding: 0 .3em; border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 4px;
  font: 500 .72rem/1.5 "Inter Variable", Inter, sans-serif; text-align: center; color: inherit; background: var(--panel); }
.cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 430px), 1fr)); gap: .8rem; margin: .8rem 0; align-items: start; }
article { border: 1px solid var(--line); background: var(--panel); border-radius: 14px; padding: 1rem 1.2rem; transition: border-color .15s, box-shadow .15s; scroll-margin: 90px; }
article.current { border-color: light-dark(#9a9aa2, #5c5c5c); box-shadow: 0 0 0 3px light-dark(#1a1a1e14, #ffffff12); }
article > small { color: var(--muted); }
h2 { display: flex; flex-wrap: wrap; gap: .3rem; align-items: baseline; font-size: 1.05rem; font-weight: 560; margin: .3rem 0 .5rem; overflow-wrap: anywhere; }
h2 select { font: inherit; font-size: .86rem; font-weight: 450; background: light-dark(#ffffff, #121212); border: 1px solid var(--line); border-radius: 7px; padding: .15rem .3rem; color: inherit; }
.name-link { font-weight: 560; text-decoration: underline; text-decoration-color: var(--line); text-underline-offset: 3px; }
.name-link:hover { text-decoration-color: currentColor; }
blockquote { margin: 0 0 .8rem; padding: .1rem 0 .1rem .8rem; border-left: 2px solid var(--line); color: var(--muted); font-size: .9rem; line-height: 1.55; overflow-wrap: anywhere; }
.actions { display: flex; gap: .6rem; align-items: center; flex-wrap: wrap; }
.actions .control { display: inline-flex; gap: .35rem; align-items: center; }
.actions .source-jump { margin: 0 0 0 auto; }
.actions .source-jump svg { width: 15px; height: 15px; }
.actions small { color: var(--muted); }
.empty { color: var(--muted); }
</style>
