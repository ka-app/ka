<script setup lang="ts">
import OntologyView from "./OntologyView.vue";
import RenameEntity from "./RenameEntity.vue";
import EvidenceView from "./EvidenceView.vue";
import TeamModal from "./TeamModal.vue";
import { ArrowLeft } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import ForceGraph from "./ForceGraph.vue";
import EntityPage from "./EntityPage.vue";
import FluidSelect from "./FluidSelect.vue";
import { countKinds } from "./forceGraph";
import {
  Search,
  ArrowUpRight,
  ArrowLeftRight,
  Ban,
  Pencil,
  Users,
  Waypoints,
  BookOpen,
  PanelTopOpen,
} from "@lucide/vue";
import { call, clock, type Item } from "./api";
import { HIERARCHY_RELATIONS, kindColor, QUICK_RELATIONS, sceneOf, verb, verbs } from "./relations";
import { t, errorText } from "./i18n";
import { entityLabel } from "./entityText";
type Node = { id: string; kind: string; label: string; rank?: number };
type Proof = {
  item: string;
  cid: number;
  text: string;
  page: number;
  start: number;
};
type Edge = {
  source: string;
  target: string;
  kind: string;
  count: number;
  proofs: Proof[];
  status: string;
};
const props = defineProps<{ session: string; items: Item[]; space: string; focus?: string }>();
const emit = defineEmits<{ source: [string, number?]; home: []; changed: []; leave: [] }>();
const renamable = ["PER", "NAME", "ORG", "PROJECT", "LOC", "TERM", "ROLE", "EVENT", "METHOD"];
// Après un renommage la case change d'identifiant : on resélectionne le nom gardé.
async function renamed(name: string) {
  await load();
  const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  selectedId.value = allNodes.value.find((n) => n.kind !== "DOC" && plain(n.label) === plain(name))?.id ?? "";
  if (entityId.value) entityId.value = selectedId.value;
  emit("changed");
}
const types = computed<Record<string, [string, string]>>(() =>
  Object.fromEntries(
    Object.entries({
      DOC: t("graphPage.typeDoc"),
      PROJECT: entityLabel("PROJECT"),
      TERM: entityLabel("TERM"),
      PER: entityLabel("PER"),
      ROLE: entityLabel("ROLE"),
      DATE: entityLabel("DATE"),
      MONEY: entityLabel("MONEY"),
      CONTACT: entityLabel("CONTACT"),
      EVENT: entityLabel("EVENT"),
      METHOD: entityLabel("METHOD"),
      ORG: entityLabel("ORG"),
      LOC: entityLabel("LOC"),
      NAME: t("graphPage.typeName"),
      SPEAKER: t("graphPage.typeSpeaker"),
    }).map(([kind, name]) => [kind, [name, kindColor(kind)]]),
  ),
);
const allNodes = ref<Node[]>([]),
  allEdges = ref<Edge[]>([]),
  showSources = ref(false),
  showTogether = ref(true),
  hierarchyOnly = ref(false),
  showTeamModal = ref(false),
  linkTarget = ref(""),
  linkLabel = ref(""),
  linkReverse = ref(false),
  showRename = ref(false),
  selectedId = ref(""),
  query = ref(""),
  tab = ref("graphe"),
  issue = ref(""),
  loading = ref(true),
  /** La page d'entité ouverte, ou rien pour la carte. */
  entityId = ref(props.focus ?? ""),
  hidden = ref(new Set<string>());
// Les dates, montants et contacts encombrent la grande carte : masqués par défaut, un clic les montre.
for (const kind of ["DATE", "MONEY", "CONTACT"]) hidden.value.add(kind);
watch(
  () => props.focus,
  (id) => {
    if (id) openEntity(id);
  },
);
// Les pages ouvertes l'une après l'autre : « Graphe ← » revient à la précédente, puis là d'où l'on venait.
const visited = ref<string[]>([]);
function openEntity(id: string) {
  if (!id || id.startsWith("doc:")) return;
  if (entityId.value && entityId.value !== id) visited.value.push(entityId.value);
  selectedId.value = id;
  entityId.value = id;
  tab.value = "graphe";
  document.querySelector(".scroll")?.scrollTo({ top: 0 });
}
function closeEntity() {
  const previous = visited.value.pop();
  if (previous) {
    entityId.value = previous;
    selectedId.value = previous;
  } else if (props.focus) emit("leave");
  else entityId.value = "";
}
function showOnMap(id: string) {
  visited.value = [];
  entityId.value = "";
  tab.value = "graphe";
  selectedId.value = id;
}
function toggleKind(kind: string) {
  const next = new Set(hidden.value);
  if (next.has(kind)) next.delete(kind);
  else next.add(kind);
  hidden.value = next;
}
let version = 0;
async function load() {
    const stamp = ++version;
    try {
      const data = await call<{ nodes: Node[]; edges: Edge[] }>("graph", {
        session: props.session,
        space: props.space || null,
      });
      if (stamp !== version) return;
      allNodes.value = data.nodes;
      allEdges.value = data.edges;
      issue.value = "";
      if (!data.nodes.some((n) => n.id === selectedId.value))
        selectedId.value = "";
    } catch (err) {
      if (stamp === version) issue.value = errorText(err);
    } finally {
      if (stamp === version) loading.value = false;
    }
}
watch(() => [props.session, props.items, props.space], load, { immediate: true });
// Les fichiers restent les preuves des liens, mais ne sont des points de la carte que sur demande.
const edges = computed(() =>
  allEdges.value.filter(
    (e) =>
      (showSources.value || e.kind !== "mentions") &&
      (showTogether.value || e.kind !== "together") &&
      (!hierarchyOnly.value || HIERARCHY_RELATIONS.has(e.kind)),
  ),
);
const nodes = computed(() =>
  allNodes.value.filter((n) => (showSources.value || n.kind !== "DOC") && (!hidden.value.has(n.kind) || n.id === selectedId.value)),
);
const legend = computed(() => countKinds(allNodes.value.filter((n) => n.kind !== "DOC" && n.kind !== "SPEAKER")));
async function review(edge: { source: string; target: string; kind: string }, state: string) {
  try {
    await call("link_review", {
      session: props.session,
      space: props.space || null,
      source: edge.source,
      target: edge.target,
      kind: edge.kind,
      state,
    });
    await load();
  } catch (err) {
    issue.value = errorText(err);
  }
}
function canonicalRelation(raw: string) {
  const clean = raw.trim();
  const match = QUICK_RELATIONS.find((k) => verb(k).toLowerCase() === clean.toLowerCase());
  return match ?? clean;
}
async function addLink() {
  const kind = canonicalRelation(linkLabel.value);
  if (!selectedId.value || !linkTarget.value || !kind) return;
  const source = linkReverse.value ? linkTarget.value : selectedId.value;
  const target = linkReverse.value ? selectedId.value : linkTarget.value;
  await review({ source, target, kind }, "ajouté");
  linkLabel.value = "";
  linkTarget.value = "";
  linkReverse.value = false;
}
function defineFromTogether(e: Edge) {
  const other = e.source === selectedId.value ? e.target : e.source;
  linkTarget.value = other;
  linkReverse.value = false;
  if (!linkLabel.value.trim()) linkLabel.value = verb("responsable");
}
async function hideSelectedNode() {
  if (!selectedId.value || selectedId.value.startsWith("doc:")) return;
  try {
    await call("graph_hide_node", {
      session: props.session,
      space: props.space || null,
      id: selectedId.value,
    });
    selectedId.value = "";
    await load();
    emit("changed");
  } catch (err) {
    issue.value = errorText(err);
  }
}
async function onTeamCreated(res: { docId: string; nodeId: string; links: number }) {
  showTeamModal.value = false;
  await load();
  selectedId.value = res.nodeId;
  emit("changed");
}
const renamableOthers = computed(() =>
  [...new Set(allNodes.value.filter((n) => renamable.includes(n.kind) && n.id !== selectedId.value).map((n) => n.label))]
    .sort((a, b) => a.localeCompare(b)),
);
const byId = computed(() => new Map(nodes.value.map((n) => [n.id, n])));
const selected = computed(() => byId.value.get(selectedId.value));
// Le canevas tient des milliers de points : la carte montre tout ce qui a au moins un lien.
const base = computed(() => sceneOf(nodes.value, edges.value, 2500));
const order = computed(() => base.value.order);
const normalize = (s: string) =>
  s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const matches = computed(() =>
  order.value.filter((n) =>
    normalize(n.label).includes(normalize(query.value.trim())),
  ),
);
const adjacent = computed(() =>
  edges.value
    .filter(
      (e) => e.source === selectedId.value || e.target === selectedId.value,
    )
    .sort(
      (a, b) =>
        Number(a.kind === "mentions") - Number(b.kind === "mentions") ||
        Number(a.kind === "together") - Number(b.kind === "together"),
    ),
);
// La sélection n'enlève aucun point : elle ajoute seulement ceux qui manquaient à la carte.
const scene = computed(() => {
  const ids = new Set(base.value.ids);
  if (selected.value && !ids.has(selected.value.id)) {
    ids.add(selected.value.id);
    for (const e of adjacent.value) ids.add(e.source).add(e.target);
  }
  return {
    points: nodes.value.filter((n) => ids.has(n.id)),
    links: edges.value.filter((e) => ids.has(e.source) && ids.has(e.target)),
  };
});
// Les points trouvés par la recherche restent allumés sur la carte.
const marked = computed(() => (query.value.trim() ? new Set(matches.value.slice(0, 200).map((n) => n.id)) : undefined));
function pick(id: string) {
  selectedId.value = id;
  showRename.value = false;
  linkReverse.value = false;
  query.value = "";
}
const kindOf = (kind: string) => types.value[kind] ?? [kind, "#aeaeae"];
const statusName = (s: string) => (({ "ajouté": t("graphPage.addedByYou"), "proposé": t("evidence.proposed"), "confirmé": t("evidence.confirmed"), "rejeté": t("evidence.rejected") }) as Record<string, string>)[s] ?? s;
// Le nom d'un point, même masqué par la légende (une date ou un montant cité avec le point choisi).
const allById = computed(() => new Map(allNodes.value.map((n) => [n.id, n])));
const nodeName = (id: string) => allById.value.get(id)?.label ?? id;
function sourceName(p: Proof) {
  const item = props.items.find((i) => i.id === p.item);
  return (
    (item?.title ?? t("graphPage.openItem")) +
    (p.page
      ? " · " + t("common.page", { n: p.page })
      : item?.kind === "audio"
        ? " · " + clock(p.start)
        : "")
  );
}
</script>
<template>
  <main class="graph-page">
    <button v-if="!entityId || tab !== 'graphe'" class="back" @click="emit('home')"><ArrowLeft aria-hidden="true" />{{ t("overview.home") }}</button>
    <div v-if="!entityId || tab !== 'graphe'" class="graph-heading">
      <div>
        <div class="eyeline">{{ t("graphPage.eyeline") }}</div>
        <h1>{{ t("graphPage.title") }}</h1>
      </div>
      <nav v-fluid="{ items: 'button', selected: '.on' }" class="switcher" :aria-label="t('graphPage.views')">
        <button :class="{ on: tab === 'graphe' }" :aria-pressed="tab === 'graphe'" @click="tab = 'graphe'">
          <Waypoints aria-hidden="true" />{{ t("graphPage.title") }}</button
        ><button
          :class="{ on: tab === 'ontologie' }"
          :aria-pressed="tab === 'ontologie'"
          @click="tab = 'ontologie'"
        >
          <BookOpen aria-hidden="true" />{{ t("graphPage.ontology") }}
        </button>
          <button :class="{on:tab==='faits'}" :aria-pressed="tab === 'faits'" @click="tab='faits'">{{ t("evidence.title") }}</button>
      </nav>
    </div>
    <EntityPage
      v-if="entityId && tab === 'graphe' && !loading && !issue"
      :session="session"
      :space="space"
      :id="entityId"
      :types="types"
      :others="allNodes"
      :back-label="visited.length || focus ? t('common.back') : t('graphPage.graph')"
      @back="closeEntity"
      @open="openEntity"
      @map="showOnMap"
      @source="(id, cid) => emit('source', id, cid)"
      @changed="load(); emit('changed')"
      @renamed="renamed"
    />
    <div v-if="tab === 'graphe' && !entityId" class="graph-options">
      <label><input type="checkbox" v-model="hierarchyOnly" /> {{ t("graphPage.hierarchyMode") }}</label>
      <label><input type="checkbox" v-model="showTogether" /> {{ t("graphPage.showTogether") }}</label>
      <label><input type="checkbox" v-model="showSources" /> {{ t("graphPage.showSources") }}</label>
      <button type="button" class="control team-btn" @click="showTeamModal = true">
        <Users :size="14" aria-hidden="true" />{{ t("graphPage.newTeam") }}
      </button>
    </div>
    <div v-if="tab === 'graphe' && !entityId && legend.length" class="legend" role="group" :aria-label="t('graphPage.legend')">
      <button
        v-for="[kind, count] in legend"
        :key="kind"
        type="button"
        :aria-pressed="!hidden.has(kind)"
        :title="t(hidden.has(kind) ? 'graphPage.showKind' : 'graphPage.hideKind', { kind: kindOf(kind)[0].toLowerCase() })"
        @click="toggleKind(kind)"
      >
        <i :style="{ background: kindOf(kind)[1] }" />{{ kindOf(kind)[0] }}<small>{{ count }}</small>
      </button>
    </div>
    <p v-if="issue" class="notice" role="alert">{{ issue }}</p>
    <p v-else-if="loading" class="secondary" role="status">{{ t("graphPage.loading") }}</p>
    <template v-else-if="tab === 'graphe' && !entityId">
      <div class="graph-grid">
        <section class="graph-canvas" :aria-label="t('graphPage.map')">
          <div class="map-caption">
            {{ t("graphPage.counts", { nodes: nodes.length, edges: edges.length }) }}
          </div>
          <div v-if="!scene.points.length" class="map-empty">
            <Waypoints aria-hidden="true" />
            <h2>{{ nodes.length ? t("graphPage.noLinkTitle") : t("graphPage.emptyTitle") }}</h2>
            <p>{{ nodes.length ? t("graphPage.noLinkText") : t("graphPage.emptyText") }}</p>
          </div>
          <ForceGraph
            v-else
            :nodes="scene.points"
            :edges="scene.links"
            :selected="selectedId"
            :marked="marked"
            :memory-key="'graph:' + session + ':' + space"
            @select="pick"
            @open="openEntity"
          />
        </section>
        <aside v-fluid="{ items: '.node-result' }" class="graph-inspector">
          <label class="graph-search"
            ><Search aria-hidden="true" /><input
              v-model="query"
              type="search"
              :placeholder="t('graphPage.search')"
              :aria-label="t('graphPage.search')"
          /></label>
          <template v-if="query.trim() || !selected">
            <h2>{{ query.trim() ? t("graphPage.results") : t("graphPage.allNodes") }}</h2>
            <p v-if="!matches.length" class="secondary" role="status">{{ t("graphPage.noNode") }}</p>
            <button
              v-for="n in matches.slice(0, 100)"
              :key="n.id"
              class="node-result"
              @click="pick(n.id)"
            >
              <i :style="{ background: kindOf(n.kind)[1] }" aria-hidden="true" /><span>{{
                n.label
              }}</span
              ><small>{{ kindOf(n.kind)[0] }}</small>
            </button>
            <small v-if="matches.length > 100"
              >{{ t("graphPage.narrow") }}</small
            >
          </template>
          <template v-else>
            <button class="small-link" @click="selectedId = ''">
              <span aria-hidden="true">←</span> {{ t("graphPage.backToNodes") }}
            </button>
            <div class="node-type" :style="{ color: kindOf(selected.kind)[1] }">
              {{ kindOf(selected.kind)[0] }}
            </div>
            <div class="node-head-row">
              <h2 class="node-title">{{ selected.label }}</h2>
              <div class="node-head-actions">
                <button
                  v-if="renamable.includes(selected.kind)"
                  type="button"
                  class="icon-action node-rename-btn"
                  :title="t('graphPage.renameThis')"
                  :aria-label="t('graphPage.renameThis')"
                  :aria-expanded="showRename"
                  @click="showRename = !showRename"
                >
                  <Pencil :size="14" aria-hidden="true" />
                </button>
                <button
                  v-if="selected.kind !== 'DOC'"
                  type="button"
                  class="icon-action node-rename-btn"
                  :title="t('graphPage.hideNode')"
                  :aria-label="t('graphPage.hideNode')"
                  @click="hideSelectedNode"
                >
                  <Ban :size="14" aria-hidden="true" />
                </button>
              </div>
            </div>
            <button v-if="selected.kind !== 'DOC'" class="control open-page" @click="openEntity(selected.id)">
              <PanelTopOpen :size="14" aria-hidden="true" />{{ t("graphPage.openPage") }}
            </button>
            <RenameEntity
              v-if="showRename && renamable.includes(selected.kind)"
              :key="selected.id"
              :session="session"
              :space="space"
              :name="selected.label"
              :kind="selected.kind"
              :others="renamableOthers"
              @renamed="showRename = false; renamed($event)"
            />
            <button
              v-if="selected.kind === 'DOC'"
              class="source-jump"
              @click="emit('source', selected.id.slice(4))"
            >
              {{ t("graphPage.openItem") }} <ArrowUpRight aria-hidden="true" />
            </button>
            <p v-if="!adjacent.length" class="secondary">
              {{ t("graphPage.noRelation") }}
            </p>
            <article
              v-for="e in adjacent"
              :key="e.source + e.kind + e.target"
              class="graph-relation"
            >
              <button
                class="relation-label"
                @click="pick(e.source === selected.id ? e.target : e.source)"
                @dblclick="openEntity(e.source === selected.id ? e.target : e.source)"
              >
                {{ nodeName(e.source) }} <em>{{ verb(e.kind) }}</em>
                {{ nodeName(e.target) }}
              </button>
              <div v-if="e.kind === 'together'" class="together-actions">
                <button @click="defineFromTogether(e)">{{ t("graphPage.defineLink") }}</button>
                <button @click="review(e, 'rejeté')">{{ t("graphPage.unlink") }}</button>
              </div>
              <div v-else-if="e.kind !== 'mentions'" class="link-actions">
                <small>{{ statusName(e.status) }}</small>
                <button v-if="e.status === 'proposé'" @click="review(e, 'confirmé')">{{ t("common.confirm") }}</button>
                <button v-if="e.status !== 'ajouté'" @click="review(e, 'rejeté')">{{ t("evidence.reject") }}</button>
                <button v-else @click="review(e, 'proposé')">{{ t("common.delete") }}</button>
              </div>
              <details v-if="e.count">
                <summary>
                  {{ t("graphPage.occurrences", { n: e.count }) }}
                </summary>
                <div
                  v-for="p in e.proofs"
                  :key="p.item + ':' + p.cid"
                  class="graph-proof"
                >
                  <p>{{ p.text }}</p>
                  <button
                    class="source-jump"
                    @click="emit('source', p.item, p.cid)"
                  >
                    {{ sourceName(p) }} <ArrowUpRight aria-hidden="true" />
                  </button>
                </div>
              </details>
            </article>
            <form v-if="selected.kind !== 'DOC'" class="link-form" @submit.prevent="addLink">
              <div class="link-form-head">
                <h3>{{ t("graphPage.createLink") }}</h3>
                <button
                  type="button"
                  class="swap-btn"
                  :title="t('graphPage.swapDirection')"
                  @click="linkReverse = !linkReverse"
                >
                  <ArrowLeftRight :size="13" aria-hidden="true" />{{ t("graphPage.swapShort") }}
                </button>
              </div>
              <p class="link-preview">
                <strong>{{ linkReverse ? (linkTarget ? nodeName(linkTarget) : "…") : selected.label }}</strong>
                <span>{{ linkLabel.trim() || "…" }}</span>
                <strong>{{ linkReverse ? selected.label : (linkTarget ? nodeName(linkTarget) : "…") }}</strong>
              </p>
              <div class="quick-relations" role="group" :aria-label="t('graphPage.quickRelations')">
                <button
                  v-for="rel in QUICK_RELATIONS"
                  :key="rel"
                  type="button"
                  class="quick-rel"
                  :class="{ on: canonicalRelation(linkLabel) === rel }"
                  @click="linkLabel = verb(rel)"
                >
                  {{ verb(rel) }}
                </button>
              </div>
              <input v-model="linkLabel" maxlength="60" required :placeholder="t('graphPage.linkPlaceholder')" :aria-label="t('graphPage.linkKind')" />
              <FluidSelect
                v-model="linkTarget"
                full
                :placeholder="t('graphPage.toEllipsis')"
                :aria-label="t('graphPage.to')"
                :options="order.filter((x) => x.kind !== 'DOC' && x.id !== selectedId).slice(0, 300).map((n) => ({ value: n.id, label: n.label }))"
              />
              <button class="control">{{ t("tasks.add") }}</button>
              <small class="secondary">{{ t("graphPage.addedNoProof") }}</small>
            </form>
          </template>
        </aside>
      </div>
      <p class="graph-hint">
        {{ t("graphPage.hintMap") }}
      </p>
      <p v-if="scene.points.length < nodes.length" class="graph-hint">
        {{ t("graphPage.offMap", { n: nodes.length - scene.points.length }) }}
      </p>
    </template>
    <EvidenceView v-else-if="tab==='faits'" :session="session" :space="space" @source="(id,cid)=>emit('source',id,cid)" />
    <OntologyView
      v-else
      :nodes="allNodes"
      :edges="allEdges"
      :types="types"
      :verbs="verbs"
      :session="session"
      :space="space"
      @changed="
        load();
        emit('changed');
      "
      @source="(id, cid) => emit('source', id, cid)"
      @page="openEntity"
      @graph="
        (id) => {
          tab = 'graphe';
          pick(id);
        }
      "
    />
    <TeamModal
      v-if="showTeamModal"
      :session="session"
      :space="space"
      :nodes="allNodes"
      @close="showTeamModal = false"
      @created="onTeamCreated"
    />
  </main>
</template>
<style scoped>
.legend{display:flex;flex-wrap:wrap;gap:.35rem;margin:0 0 .8rem}
.legend button{display:inline-flex;gap:.35rem;align-items:center;padding:.22rem .6rem;border:1px solid var(--line);border-radius:999px;font-size:.78rem;transition:opacity .15s,background .15s}
.legend button i{width:8px;height:8px;border-radius:50%}
.legend button small{color:var(--muted);font-size:.7rem}
.legend button[aria-pressed="false"]{opacity:.45}
.legend button[aria-pressed="false"] i{background:transparent!important;outline:1px solid var(--muted)}
.open-page{display:inline-flex;gap:.4rem;align-items:center;margin:0 0 .8rem;font-size:.8rem}
.node-head-row{display:flex;align-items:center;justify-content:space-between;gap:.5rem}
.node-head-row .node-title{margin:0;min-width:0;overflow-wrap:anywhere}
.node-head-actions{display:flex;gap:.3rem;flex:none}
.node-rename-btn{width:30px;height:30px;flex:none}
.graph-options{display:flex;gap:1.2rem;flex-wrap:wrap;align-items:center;margin:.4rem 0 .8rem;color:var(--muted);font-size:.85rem}
.team-btn{margin-left:auto;font-size:.8rem;padding:.35rem .7rem}
.link-actions,.together-actions{display:flex;gap:.6rem;align-items:center;font-size:.8rem}.link-actions small,.together-actions small{color:var(--muted)}.link-actions button,.together-actions button{text-decoration:underline}
.link-form{display:grid;grid-template-columns:minmax(0,1fr);gap:.45rem;margin-top:1rem}.link-form h3{font-size:.9rem;margin:0}.link-form input,.link-form select{background:light-dark(#ffffff, #171717);border:1px solid var(--line);border-radius:8px;padding:.45rem;color:inherit;width:100%;min-width:0}
.link-form-head{display:flex;align-items:center;justify-content:space-between;gap:.5rem;min-width:0}
.swap-btn{display:inline-flex;align-items:center;gap:.3rem;font-size:.75rem;color:var(--muted);padding:.2rem .5rem;border:1px solid var(--line);border-radius:7px;flex:none;white-space:nowrap}
.swap-btn:hover{color:inherit;border-color:light-dark(#9a9aa2,#666)}
.link-preview{margin:0;font-size:.8rem;color:var(--muted);display:flex;flex-wrap:wrap;gap:.3rem;align-items:center}
.link-preview strong{color:inherit;font-weight:540}
.quick-relations{display:flex;flex-wrap:wrap;gap:.3rem}
.quick-rel{padding:.2rem .5rem;border:1px solid var(--line);border-radius:999px;font-size:.75rem;color:var(--muted);transition:background .15s,border-color .15s,color .15s}
.quick-rel:hover,.quick-rel.on{background:light-dark(#efeff1,#282828);border-color:light-dark(#9a9aa2,#6f6f6f);color:inherit}
</style>
