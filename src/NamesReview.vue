<script setup lang="ts">
// Au même endroit : les doublons probables et les noms à corriger dans tous les vocaux et notes.
import { computed, ref } from "vue";
import { call } from "./api";
import { toCorrect, type Pair, type People, type Side, type Suggestion } from "./names";
import { t, errorText, serverText } from "./i18n";

const props = defineProps<{ session: string; space: string; data: People; saving: boolean }>();
const emit = defineEmits<{
  source: [string];
  run: [work: () => Promise<unknown>];
  error: [string];
}>();
const PAGE = 8;
const text = ref(true),
  shownPairs = ref(PAGE),
  shownNames = ref(PAGE),
  asked = ref<{ pair: Pair; old: Side; kept: Side; effect: string }>();
const api = <T,>(op: string, args: Record<string, unknown> = {}) =>
  call<T>(op, { session: props.session, space: props.space || null, ...args });
const suggestions = computed(() => toCorrect(props.data));
const several = (heard: string) => suggestions.value.filter((s) => s.heard === heard).length > 1;
const key = (p: Pair) => [p.keep.kind, p.keep.name, p.other.kind, p.other.name].join("|");

// Un remplacement touche des textes : on dit d'abord combien.
async function propose(pair: Pair, old: Side, kept: Side) {
  try {
    const p = await api<{ vocals: number; notes: number; places: number }>("people_preview", { old: old.name, new: kept.name, kind: kept.kind });
    const effect = !text.value
      ? t("names.graphOnly")
      : p.places
        ? t("names.rewrites", { places: p.places, vocals: p.vocals, notes: p.notes })
        : t("names.nothingToRewrite");
    asked.value = { pair, old, kept, effect };
  } catch (e) {
    emit("error", errorText(e));
  }
}
function merge() {
  const chosen = asked.value!;
  asked.value = undefined;
  emit("run", () => api("people_rename", { old: chosen.old.name, new: chosen.kept.name, kind: chosen.kept.kind, text: text.value }));
}
const different = (p: Pair) => emit("run", () => api("people_distinct", { a: p.keep.name, b: p.other.name }));
const decide = (s: Suggestion, ids: string[], accept: boolean) =>
  emit("run", () => api("name_decide", { ids, id: ids[0], heard: s.heard, canonical: s.canonical, accept }));
</script>
<template>
  <section class="names-review" :aria-label="t('names.title')">
    <p v-if="!data.pairs.length && !suggestions.length" class="empty">{{ t("names.empty") }}</p>
    <template v-if="data.pairs.length">
      <h2>{{ t("names.same") }}</h2>
      <label class="choice"><input v-model="text" type="checkbox" />{{ t("names.fixTextToo") }}</label>
      <div class="cards">
        <article v-for="p in data.pairs.slice(0, shownPairs)" :key="key(p)">
          <small>{{ serverText(p.reason) }}<template v-if="p.shared"> · {{ t("names.sharedIn", { n: p.shared }) }}</template></small>
          <h3>{{ t("common.quoted", { text: p.other.name }) }} <em>{{ t("names.items", { n: p.other.documents }) }}</em> · {{ t("common.quoted", { text: p.keep.name }) }} <em>{{ t("names.items", { n: p.keep.documents }) }}</em></h3>
          <div v-if="p.other.quote || p.keep.quote" class="contexts">
            <button v-for="side in [p.other, p.keep].filter((x) => x.quote)" :key="side.name" class="context" @click="emit('source', side.quote!.item)">
              <span>{{ side.name }}</span>{{ side.quote!.text }}
            </button>
          </div>
          <template v-if="asked && key(asked.pair) === key(p)">
            <p>{{ t("names.keep", { name: asked.kept.name }) }} {{ asked.effect }}</p>
            <div class="actions">
              <button class="primary-choice" :disabled="saving" @click="merge">{{ t("common.confirm") }}</button>
              <button class="control" :disabled="saving" @click="asked = undefined">{{ t("names.goBack") }}</button>
            </div>
          </template>
          <div v-else class="actions">
            <button class="control" :disabled="saving" @click="propose(p, p.other, p.keep)">{{ t("names.yesKeep", { name: p.keep.name }) }}</button>
            <button class="control" :disabled="saving" @click="propose(p, p.keep, p.other)">{{ t("names.yesKeep", { name: p.other.name }) }}</button>
            <button class="control quiet-choice" :disabled="saving" @click="different(p)">{{ t("names.different") }}</button>
          </div>
        </article>
      </div>
      <button v-if="data.pairs.length > shownPairs" class="control" @click="shownPairs += PAGE">{{ t("names.showMore", { n: data.pairs.length - shownPairs }) }}</button>
      <p v-if="data.morePairs" class="secondary">{{ t("names.morePairs", { n: data.morePairs }) }}</p>
    </template>
    <template v-if="suggestions.length">
      <h2>{{ t("names.toFix") }}</h2>
      <div class="cards">
        <article v-for="s in suggestions.slice(0, shownNames)" :key="s.heard + '|' + s.canonical">
          <small>{{ t("names.items", { n: s.items.length }) }}</small>
          <h3>{{ t("ui.isItBefore", { heard: s.heard }) }}{{ s.canonical }}{{ t("ui.isItAfter") }}</h3>
          <p v-if="several(s.heard)" class="secondary">{{ t("names.several") }}</p>
          <div class="actions">
            <button v-if="!several(s.heard)" class="primary-choice" :disabled="saving" @click="decide(s, s.items.map((i) => i.id), true)">{{ t("names.yesEverywhere") }}</button>
            <button class="control" :disabled="saving" @click="decide(s, [s.items[0].id], false)">{{ t("ui.no") }}</button>
          </div>
          <details :open="several(s.heard)">
            <summary>{{ t("names.itemByItem") }}</summary>
            <p v-for="i in s.items" :key="i.id" class="line">
              <button class="small-link" @click="emit('source', i.id)">{{ i.title }}</button>
              <button class="control" :disabled="saving" :aria-label="t('names.yesInLabel', { title: i.title })" @click="decide(s, [i.id], true)">{{ t("names.yesHere") }}</button>
            </p>
          </details>
        </article>
      </div>
      <button v-if="suggestions.length > shownNames" class="control" @click="shownNames += PAGE">{{ t("names.showMore", { n: suggestions.length - shownNames }) }}</button>
    </template>
  </section>
</template>
<style scoped>
h2{font-size:1.05rem;margin:1.4rem 0 .5rem}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,430px),1fr));gap:.8rem;margin:.7rem 0;align-items:start}
article{border:1px solid var(--line);background:var(--panel);border-radius:14px;padding:1rem 1.2rem}
article>small{color:var(--muted)}
h3{font-size:1rem;font-weight:560;margin:.3rem 0 .8rem;overflow-wrap:anywhere}
h3 em{font-style:normal;font-weight:400;font-size:.8rem;color:var(--muted)}
article p{margin:0 0 .7rem;font-size:.9rem}
.actions{display:flex;gap:.5rem;flex-wrap:wrap;align-items:center}
.primary-choice{background:light-dark(#18181b,#ededed);color:light-dark(#ffffff,#171717);border-radius:8px;padding:.45rem .9rem;font-weight:560}
.primary-choice:disabled{opacity:.45}
.quiet-choice{color:var(--muted)}
.line{display:flex;gap:.8rem;align-items:center;justify-content:space-between;margin:.4rem 0 0!important}
.choice{display:flex;gap:.5rem;align-items:center;font-size:.86rem;color:var(--muted);cursor:pointer}
.contexts{display:grid;gap:.35rem;margin:0 0 .8rem}
.context{text-align:left;padding:.1rem 0 .1rem .7rem;border-left:2px solid var(--line);color:var(--muted);font-size:.84rem;line-height:1.5;overflow-wrap:anywhere}
.context span{display:block;color:inherit;font-size:.72rem;text-transform:uppercase;letter-spacing:.06em;opacity:.8}
.context:hover{border-left-color:var(--muted)}
details{margin-top:.7rem;font-size:.86rem;color:var(--muted)}
summary{cursor:pointer}
</style>
