<script setup lang="ts">
// Tout ce que Coffre propose et que toi seul peux confirmer : relations lues dans les textes et faits.
import { computed, ref, watch } from "vue";
import { ArrowLeft, Lock, Undo2 } from "@lucide/vue";
import { call } from "./api";
import NamesReview from "./NamesReview.vue";
import NameHistory from "./NameHistory.vue";
import ReviewQueue from "./ReviewQueue.vue";
import ThinkingIndicator from "./ThinkingIndicator.vue";
import { toCorrect, type Change, type People } from "./names";
import { pendingRows, suggestionRows, type Row } from "./review";
import { t, errorText } from "./i18n";

type Tab = "noms" | "relations" | "rapprochements" | "historique";
const props = defineProps<{ session: string; space: string; name: string; isolated: boolean; revision: number; start?: Tab }>();
const emit = defineEmits<{ source: [string, number?]; home: []; changed: []; entity: [string] }>();
const rows = ref<Row[]>([]),
  ideas = ref<Row[]>([]),
  loading = ref(true),
  saving = ref(false),
  issue = ref(""),
  /** Les décisions de la séance, la plus récente en dernier : chacune s'annule dans l'ordre inverse. */
  done = ref<{ row: Row; done: string }[]>([]),
  people = ref<People>(),
  tab = ref<Tab>(props.start ?? "noms"),
  stale = ref(false),
  page = ref<HTMLElement>();
const last = computed(() => done.value[done.value.length - 1]);
let version = 0;
const namesWaiting = computed(() => (people.value ? people.value.pairs.length + toCorrect(people.value).length : 0));
const api = <T,>(op: string, args: Record<string, unknown> = {}) =>
  call<T>(op, { session: props.session, space: props.space || null, ...args });

async function load() {
  const stamp = ++version;
  try {
    const [names, found, suggested] = await Promise.all([api<People>("people"), pendingRows(api), suggestionRows(api).catch(() => [])]);
    if (stamp !== version) return;
    rows.value = found;
    ideas.value = suggested;
    people.value = names;
    stale.value = false;
  } catch (e) {
    if (stamp === version) issue.value = errorText(e);
  } finally {
    if (stamp === version) loading.value = false;
  }
}
watch(() => [props.session, props.space], load, { immediate: true });
// La lecture des dépôts ajoute des propositions n'importe où dans la liste : la recharger pendant qu'on défile
// fait sauter la page. En haut de page on actualise ; plus bas, on le propose.
watch(
  () => props.revision,
  () => {
    const box = page.value?.closest(".scroll");
    if (loading.value || (!rows.value.length && !ideas.value.length && !namesWaiting.value) || !box || box.scrollTop < 40) void load();
    else stale.value = true;
  },
);
async function run(work: () => Promise<unknown>) {
  saving.value = true;
  issue.value = "";
  try {
    await work();
    emit("changed");
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    await load();
    saving.value = false;
  }
}
const undoChange = (c: Change) => run(() => api("people_undo", { entry: c.id }));
async function decide(row: Row, state: "confirmé" | "rejeté") {
  if (saving.value) return;
  saving.value = true;
  try {
    await row.send(state);
    rows.value = rows.value.filter((r) => r.key !== row.key);
    ideas.value = ideas.value.filter((r) => r.key !== row.key);
    const word =
      row.type === "rapprochement"
        ? t(state === "confirmé" ? "review.linked" : "review.dismissed")
        : t(state === "confirmé" ? "graph.confirmed" : "graph.rejected");
    done.value = [...done.value.slice(-49), { row, done: word }];
    emit("changed");
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    saving.value = false;
  }
}
async function undo() {
  const latest = last.value;
  if (!latest || saving.value) return;
  saving.value = true;
  try {
    await latest.row.send("proposé");
    done.value = done.value.slice(0, -1);
    await load();
    emit("changed");
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    saving.value = false;
  }
}
</script>
<template>
  <main ref="page" class="review">
    <button class="back" @click="emit('home')"><ArrowLeft aria-hidden="true" />{{ t("overview.home") }}</button>
    <div class="eyeline">{{ t("app.toReview") }}</div>
    <h1>{{ name }} <Lock v-if="isolated" class="title-lock" :size="22" role="img" :aria-label="t('overview.isolatedSpace')" /></h1>
    <p class="secondary">{{ t("review.intro") }}</p>
    <p v-if="issue" class="notice" role="alert">{{ issue }}</p>
    <p v-if="last" class="undo" role="status">
      <span>{{ last.done }} : {{ last.row.claim }}<small v-if="done.length > 1"> · {{ t("review.sessionCount", { n: done.length }) }}</small></span>
      <button class="control" :disabled="saving" @click="undo"><Undo2 :size="14" aria-hidden="true" />{{ t("common.cancel") }}</button>
    </p>
    <nav v-fluid="{ items: 'button', selected: '[aria-pressed=true]' }" class="tabs" :aria-label="t('review.sections')">
      <button :aria-pressed="tab === 'noms'" @click="tab = 'noms'">{{ t("names.title") }}<span v-if="namesWaiting">{{ namesWaiting }}</span></button>
      <button :aria-pressed="tab === 'relations'" @click="tab = 'relations'">{{ t("review.relations") }}<span v-if="rows.length">{{ rows.length }}</span></button>
      <button :aria-pressed="tab === 'rapprochements'" @click="tab = 'rapprochements'">{{ t("review.suggestions") }}<span v-if="ideas.length">{{ ideas.length }}</span></button>
      <button :aria-pressed="tab === 'historique'" @click="tab = 'historique'">{{ t("review.history") }}<span v-if="people?.history.length">{{ people.history.length }}</span></button>
    </nav>
    <p v-if="stale" class="stale" role="status">
      {{ t("review.stale") }}
      <button class="control" :disabled="saving" @click="load">{{ t("review.refresh") }}</button>
    </p>
    <ThinkingIndicator v-if="loading" :label="t('overview.loading')" />
    <NamesReview
      v-if="people"
      v-show="tab === 'noms'"
      :session="session"
      :space="space"
      :data="people"
      :saving="saving"
      @source="(id) => emit('source', id)"
      @run="run"
      @error="(m) => (issue = m)"
    />
    <NameHistory v-if="people && tab === 'historique'" :entries="people.history" :saving="saving" @undo="undoChange" />
    <div v-show="tab === 'relations'">
      <ReviewQueue
        :rows="rows"
        :saving="saving"
        :active="tab === 'relations'"
        :empty="loading ? '' : t('review.empty')"
        @decide="decide"
        @undo="undo"
        @source="(id, cid) => emit('source', id, cid)"
        @entity="(id) => emit('entity', id)"
      />
    </div>
    <div v-show="tab === 'rapprochements'">
      <p class="secondary">{{ t("review.suggestionsIntro") }}</p>
      <ReviewQueue
        :rows="ideas"
        :saving="saving"
        :active="tab === 'rapprochements'"
        :empty="loading ? '' : t('review.noSuggestions')"
        @decide="decide"
        @undo="undo"
        @source="(id, cid) => emit('source', id, cid)"
        @entity="(id) => emit('entity', id)"
      />
    </div>
  </main>
</template>
<style scoped>
.review{width:var(--page);margin:0 auto;padding:2rem 0 2rem}
.review>.secondary{max-width:80ch}
.tabs{display:inline-flex;flex-wrap:wrap;gap:4px;padding:4px;margin:.8rem 0;border:1px solid var(--line);border-radius:12px;background:var(--panel)}
.tabs button{display:inline-flex;gap:.45rem;align-items:center;padding:.45rem .85rem;border-radius:8px;color:var(--muted);font-size:.9rem}
.tabs button[aria-pressed="true"]{background:light-dark(#ececef,#2a2a2a);color:light-dark(#18181b,#f2f2f2)}
.tabs span{min-width:20px;padding:0 6px;border-radius:10px;background:light-dark(#dedee2,#383838);font-size:.72rem;line-height:20px;text-align:center}
.stale{display:flex;gap:.8rem;align-items:center;flex-wrap:wrap;font-size:.88rem;color:var(--muted)}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,430px),1fr));gap:.8rem;margin:.8rem 0;align-items:start}
.review h1{display:flex;gap:.6rem;align-items:center;font-size:clamp(27px,4vw,40px);font-weight:500;letter-spacing:-.045em;margin:12px 0 16px}
.title-lock{flex:none;color:var(--muted)}
.review .cards>article{border:1px solid var(--line);background:var(--panel);border-radius:14px;padding:1rem 1.2rem}
.review article>small{color:var(--muted)}
.review h2{font-size:1.05rem;font-weight:560;margin:.3rem 0 .5rem}
.review blockquote{margin:0 0 .8rem;padding:.1rem 0 .1rem .8rem;border-left:2px solid var(--line);color:var(--muted);font-size:.9rem;line-height:1.55;overflow-wrap:anywhere}
.actions{display:flex;gap:.6rem;align-items:center;flex-wrap:wrap}
.actions .control{display:inline-flex;gap:.35rem;align-items:center}
.actions .source-jump{margin:0 0 0 auto}
.actions .source-jump svg{width:15px;height:15px}
.undo small{color:var(--muted)}
.undo{display:flex;gap:.8rem;align-items:center;justify-content:space-between;flex-wrap:wrap;margin:1rem 0 0;font-size:.9rem}
.undo .control{display:inline-flex;gap:.35rem;align-items:center}
</style>
