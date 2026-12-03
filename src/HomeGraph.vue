<script setup lang="ts">
// Le graphe de l'espace affiché, le même que sur son écran, et deux propositions à trancher sans quitter l'accueil.
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { Check, ListChecks, Undo2, Waypoints, X } from "@lucide/vue";
import GraphCanvas from "./GraphCanvas.vue";
import { call } from "./api";
import { toCorrect, type People } from "./names";
import { sceneOf, type GraphEdge, type GraphNode } from "./relations";
import { pendingRows, type Row } from "./review";
import { t, errorText } from "./i18n";

const props = defineProps<{ session: string; space: string; revision: number; count: number }>();
const emit = defineEmits<{ explore: []; review: ["noms" | "relations"]; changed: []; source: [string, number?] }>();
const nodes = ref<GraphNode[]>([]),
  edges = ref<GraphEdge[]>([]),
  rows = ref<Row[]>([]),
  names = ref(0),
  last = ref<{ row: Row; done: string }>(),
  saving = ref(false),
  selected = ref(""),
  loading = ref(true),
  issue = ref("");
let version = 0,
  timer: ReturnType<typeof setTimeout> | undefined;
const api = <T,>(op: string, args: Record<string, unknown> = {}) =>
  call<T>(op, { session: props.session, space: props.space || null, ...args });
async function load() {
  const stamp = ++version;
  try {
    const graph = api<{ nodes: GraphNode[]; edges: GraphEdge[] }>("graph");
    const [out, waiting, people] = await Promise.all([graph, pendingRows(api, graph), api<People>("people")]);
    if (stamp !== version) return;
    nodes.value = out.nodes;
    edges.value = out.edges;
    // Les relations d'abord : « telle personne est-elle responsable de telle autre ? ».
    rows.value = waiting.sort((a, b) => Number(a.type !== "lien") - Number(b.type !== "lien"));
    names.value = people.pairs.length + toCorrect(people).length;
    issue.value = "";
  } catch (e) {
    if (stamp === version) issue.value = errorText(e);
  } finally {
    if (stamp === version) loading.value = false;
  }
}
watch(() => [props.session, props.space], load, { immediate: true });
// La lecture avance par petits lots : on attend une pause avant de tout relire.
watch(
  () => [props.revision, props.count],
  () => {
    clearTimeout(timer);
    timer = setTimeout(() => void load(), 1500);
  },
);
onBeforeUnmount(() => {
  clearTimeout(timer);
  version++;
});
// Comme à l'ouverture de l'écran Graphe : sans les fichiers, qui ne sont que des preuves.
const scene = computed(() => {
  const points = nodes.value.filter((n) => n.kind !== "DOC");
  const links = edges.value.filter((e) => e.kind !== "mentions");
  const { ids } = sceneOf(points, links);
  return { points: points.filter((n) => ids.has(n.id)), links: links.filter((e) => ids.has(e.source) && ids.has(e.target)) };
});
// Le même chiffre que la pastille « À trancher » du haut ; les noms ne comptent que s'il ne reste qu'eux.
const total = computed(() => rows.value.length || names.value);
async function send(row: Row, state: string) {
  saving.value = true;
  try {
    await row.send(state);
    last.value = state === "proposé" ? undefined : { row, done: state === "confirmé" ? t("graph.confirmed") : t("graph.rejected") };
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
  <section class="panel graph" aria-labelledby="home-graph-title">
    <header>
      <h2 id="home-graph-title">{{ t("graph.relations") }}</h2>
      <button class="control" @click="emit('explore')"><Waypoints :size="13" aria-hidden="true" />{{ t("graph.openGraph") }}</button>
    </header>
    <p v-if="issue" class="notice" role="alert">{{ issue }}</p>
    <p v-if="loading" class="hint grow" role="status">{{ t("graph.loading") }}</p>
    <p v-else-if="!scene.points.length" class="hint grow">{{ t("graph.noLinks") }}</p>
    <div v-else class="canvas">
      <GraphCanvas
        :nodes="scene.points"
        :edges="scene.links"
        :selected="selected"
        :memory-key="'graph:' + session + ':' + space"
        framed
        @select="selected = $event"
      />
    </div>
    <div v-if="total || last" class="decide" role="group" :aria-label="t('app.toReview')">
      <div class="decide-head">
        <h3>{{ t("app.toReview") }}</h3>
        <span v-if="last" class="done" role="status" :title="last.row.claim">
          {{ last.done }}
          <button class="undo" :disabled="saving" @click="send(last.row, 'proposé')"><Undo2 :size="12" aria-hidden="true" />{{ t("common.cancel") }}</button>
        </span>
        <button v-if="total" class="control" @click="emit('review', rows.length ? 'relations' : 'noms')">
          <ListChecks :size="13" aria-hidden="true" />{{ rows.length ? t("graph.checkAll") : t("graph.checkNames") }} ({{ total }})
        </button>
      </div>
      <ul v-if="rows.length">
        <li v-for="row in rows.slice(0, 2)" :key="row.key">
          <button
            class="claim"
            :disabled="!row.source"
            :title="row.source ? t('graph.claimSeeSource', { claim: row.claim }) : row.claim"
            @click="row.source && emit('source', row.source.item, row.source.cid)"
          >
            {{ t("graph.claimQuestion", { claim: row.claim }) }}
          </button>
          <button class="answer yes" :disabled="saving || (row.type === 'fait' && !row.source)" :aria-label="t('graph.confirmLabel', { claim: row.claim })" :title="t('graph.yesRight')" @click="send(row, 'confirmé')"><Check :size="14" aria-hidden="true" /></button>
          <button class="answer" :disabled="saving" :aria-label="t('graph.rejectLabel', { claim: row.claim })" :title="t('graph.noWrong')" @click="send(row, 'rejeté')"><X :size="14" aria-hidden="true" /></button>
        </li>
      </ul>
      <p v-else-if="names" class="hint">{{ t("graph.namesToCheck", { n: names }) }}</p>
    </div>
  </section>
</template>
<style scoped>
.canvas{flex:1;min-height:0}
.grow{flex:1}
.canvas :deep(text){stroke:light-dark(#f4f4f5,#1c1c1c)}
.canvas :deep(.map-tools){left:auto;right:0;bottom:0;background:light-dark(#ffffffd9,#161616d9);border-color:transparent;opacity:0;transition:opacity .15s}
.canvas:hover :deep(.map-tools),.canvas:focus-within :deep(.map-tools){opacity:1}
@media(hover:none){.canvas :deep(.map-tools){opacity:1}}
.control{display:inline-flex;gap:.35rem;align-items:center;font-size:.78rem}
.decide{flex:none;display:grid;grid-template-columns:minmax(0,1fr);gap:4px;padding-top:6px;border-top:1px solid var(--hairline)}
.decide-head{display:flex;gap:10px;align-items:center;min-height:28px}
h3{margin:0 auto 0 0;font-size:.8rem;color:var(--warm)}
.done{display:inline-flex;gap:.5rem;align-items:center;font-size:.76rem;color:var(--muted)}
.undo{display:inline-flex;gap:.2rem;align-items:center;padding:0;text-decoration:underline}
ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:minmax(0,1fr);gap:4px}
li{display:flex;gap:4px;align-items:center;padding:3px 4px 3px 10px;border-radius:10px;background:var(--hover)}
.claim{flex:1;min-width:0;padding:4px 0;text-align:left;font-size:.83rem;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.claim:disabled{cursor:default}
.answer{flex:none;display:grid;place-items:center;width:28px;height:28px;border-radius:8px;color:var(--muted)}
.answer:hover:not(:disabled){background:var(--active);color:inherit}
.answer.yes:hover:not(:disabled){color:var(--warm)}
.hint{margin:0;font-size:.82rem;color:var(--muted)}
</style>
