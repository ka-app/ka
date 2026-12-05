<script setup lang="ts">
// La page d'une entité : ce que disent les dépôts (chaque phrase avec sa source), sa chronologie,
// ses documents, ses relations et les rapprochements que Ka suggère sans rien décider seul.
import { computed, ref, watch } from "vue";
import {
  ArrowLeft,
  ArrowLeftRight,
  ArrowUpRight,
  Check,
  FileText,
  Link2,
  Map as MapIcon,
  Mic,
  NotebookPen,
  Route,
  Sparkles,
  Undo2,
  X,
} from "@lucide/vue";
import GraphCanvas from "./GraphCanvas.vue";
import RenameEntity from "./RenameEntity.vue";
import ThinkingIndicator from "./ThinkingIndicator.vue";
import FluidSelect from "./FluidSelect.vue";
import { call, clock } from "./api";
import { kindColor, QUICK_RELATIONS, verb, type GraphNode } from "./relations";
import { t, intlLocale, errorText, serverText } from "./i18n";
import {
  byMonth,
  dateOf,
  dayOf,
  highlight,
  LINK_CHOICES,
  overview,
  splitRelations,
  type EntityPage,
  type Path,
  type Relation,
  type Suggestion,
} from "./entity";
import type { Pair, Side } from "./names";

const props = defineProps<{
  session: string;
  space: string;
  id: string;
  types: Record<string, [string, string]>;
  /** Toutes les entités du périmètre, pour chercher un chemin ou fusionner. */
  others: GraphNode[];
  backLabel?: string;
}>();
const emit = defineEmits<{
  back: [];
  open: [string];
  map: [string];
  source: [string, number?];
  changed: [];
  renamed: [string];
}>();

const page = ref<EntityPage>(),
  loading = ref(true),
  issue = ref(""),
  saving = ref(false),
  chosenKind = ref<Record<string, string>>({}),
  last = ref<{ label: string; undo: () => Promise<unknown> }>(),
  pathTo = ref(""),
  path = ref<Path>(),
  linkKind = ref("responsable"),
  linkTarget = ref(""),
  linkReverse = ref(false),
  bulkMembers = ref(""),
  bulkLeads = ref(""),
  bulkParent = ref(""),
  bulkProjects = ref(""),
  quickManager = ref(""),
  quickTeam = ref(""),
  quickLead = ref(""),
  shownDocs = ref(8),
  shownTogether = ref(6);
let version = 0;
const api = <T,>(op: string, args: Record<string, unknown> = {}) =>
  call<T>(op, { session: props.session, space: props.space || null, ...args });

async function load() {
  const stamp = ++version;
  loading.value = !page.value || page.value.node.id !== props.id;
  try {
    const data = await api<EntityPage>("entity_page", { id: props.id });
    if (stamp !== version) return;
    page.value = data;
    for (const s of data.suggestions) chosenKind.value[keyOf(s)] ??= s.kind;
    issue.value = "";
  } catch (e) {
    if (stamp === version) issue.value = errorText(e);
  } finally {
    if (stamp === version) loading.value = false;
  }
}
watch(
  () => [props.session, props.space, props.id],
  () => {
    path.value = undefined;
    pathTo.value = "";
    shownDocs.value = 8;
    void load();
  },
  { immediate: true },
);

const kindOf = (kind: string) => props.types[kind] ?? [kind, "#aeaeae"];
const names = computed(() => (page.value ? [page.value.node.label, ...page.value.aliases] : []));
const groups = computed(() => (page.value ? splitRelations(page.value.relations) : { written: [], together: [] }));
const months = computed(() => (page.value ? byMonth(page.value.timeline, intlLocale.value) : []));
const summaryLine = computed(() => (page.value ? overview(page.value, intlLocale.value) : ""));
const renamable = ["PER", "NAME", "ORG", "PROJECT", "LOC", "TERM", "ROLE", "EVENT", "METHOD"];
const label = (id: string) => page.value?.neighbors.nodes.find((n) => n.id === id)?.label ?? props.others.find((n) => n.id === id)?.label ?? id;
const DocIcon = (kind: string) => (kind === "audio" ? Mic : kind === "note" ? NotebookPen : FileText);
function where(source: { page?: number; start?: number; kind?: string }) {
  if (source.page) return t("common.page", { n: source.page });
  if (source.kind === "audio" && source.start) return clock(source.start);
  return "";
}

async function act(work: () => Promise<unknown>, done?: { label: string; undo: () => Promise<unknown> }) {
  saving.value = true;
  issue.value = "";
  try {
    await work();
    last.value = done;
    emit("changed");
    await load();
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    saving.value = false;
  }
}
const review = (r: Relation, state: string) =>
  act(() => api("link_review", { source: r.source, target: r.target, kind: r.kind, state }), {
    label: `${t(state === "confirmé" ? "graph.confirmed" : "graph.rejected")} : ${label(r.source)} ${verb(r.kind)} ${label(r.target)}`,
    undo: () => api("link_review", { source: r.source, target: r.target, kind: r.kind, state: "proposé" }),
  });
async function addEntityLink() {
  const kind = linkKind.value.trim();
  if (!page.value || !linkTarget.value || !kind) return;
  const source = linkReverse.value ? linkTarget.value : page.value.node.id;
  const target = linkReverse.value ? page.value.node.id : linkTarget.value;
  await act(() => api("link_review", { source, target, kind, state: "ajouté" }), {
    label: `${t("review.linked")} : ${label(source)} ${verb(kind)} ${label(target)}`,
    undo: () => api("link_review", { source, target, kind, state: "proposé" }),
  });
  linkTarget.value = "";
  linkReverse.value = false;
}
const renamableOthers = computed(() =>
  [...new Set(props.others.filter((n) => renamable.includes(n.kind) && n.id !== page.value?.node.id).map((n) => n.label))]
    .sort((a, b) => a.localeCompare(b, intlLocale.value)),
);
const isGroupNode = computed(() => ["ORG", "PROJECT"].includes(page.value?.node.kind ?? ""));
const isPersonNode = computed(() => ["PER", "NAME"].includes(page.value?.node.kind ?? ""));
const orgChoices = computed(() =>
  props.others.filter((n) => ["ORG", "PROJECT"].includes(n.kind) && n.id !== props.id).sort((a, b) => a.label.localeCompare(b.label, intlLocale.value)),
);
const personChoices = computed(() =>
  props.others.filter((n) => ["PER", "NAME"].includes(n.kind) && n.id !== props.id).sort((a, b) => a.label.localeCompare(b.label, intlLocale.value)),
);
const splitNames = (raw: string) =>
  raw
    .split(/[\n,;]+/)
    .map((s) => s.trim())
    .filter(Boolean);
async function addBulk(raw: string, relation: string, defaultKind: string, reverse: boolean, clear: () => void) {
  const namesList = splitNames(raw);
  if (!page.value || !namesList.length) return;
  await act(() =>
    api("graph_bulk_link", {
      anchorId: page.value!.node.id,
      kind: relation,
      reverse,
      defaultKind,
      items: namesList.map((name) => ({ name, kind: defaultKind })),
    }),
  );
  clear();
}
async function addSingleQuick(targetId: string, relation: string, clear: () => void) {
  if (!page.value || !targetId) return;
  await act(() => api("link_review", { source: page.value!.node.id, target: targetId, kind: relation, state: "ajouté" }));
  clear();
}
const keyOf = (s: Suggestion) => s.source + "|" + s.target;
const kindFor = (s: Suggestion) => chosenKind.value[keyOf(s)] ?? s.kind;
function accept(s: Suggestion) {
  const kind = kindFor(s);
  return act(() => api("entity_suggest_decide", { source: s.source, target: s.target, kind, accept: true }), {
    label: `${t("review.linked")} : ${label(s.source)} ${verb(kind)} ${label(s.target)}`,
    undo: () => api("link_review", { source: s.source, target: s.target, kind, state: "proposé" }),
  });
}
const refuse = (s: Suggestion) =>
  act(() => api("entity_suggest_decide", { source: s.source, target: s.target, accept: false }), {
    label: `${t("review.dismissed")} : ${t("data.pairAnd", { a: label(s.source), b: label(s.target) })}`,
    undo: () => api("entity_suggest_decide", { source: s.source, target: s.target, undo: true }),
  });
// Réunir deux noms dans le graphe seulement : les textes ne changent pas, et l'historique permet d'annuler.
async function merge(pair: Pair, kept: Side, old: Side) {
  await act(() => api("people_rename", { old: old.name, new: kept.name, kind: kept.kind, text: false }));
  if (page.value && kept.name !== page.value.node.label) emit("renamed", kept.name);
}
const different = (pair: Pair) => act(() => api("people_distinct", { a: pair.keep.name, b: pair.other.name }));
const twinOf = (pair: Pair) => (pair.keep.id === props.id || pair.keep.name === page.value?.node.label ? pair.other : pair.keep);
async function undo() {
  const done = last.value;
  if (!done) return;
  last.value = undefined;
  await act(done.undo);
}
async function findPath() {
  if (!pathTo.value) return;
  try {
    path.value = await api<Path>("entity_path", { from: props.id, to: pathTo.value });
  } catch (e) {
    issue.value = errorText(e);
  }
}
const pathChoices = computed(() =>
  props.others
    .filter((n) => n.id !== props.id && n.kind !== "DOC" && !["DATE", "MONEY", "CONTACT"].includes(n.kind))
    .sort((a, b) => a.label.localeCompare(b.label, intlLocale.value)),
);
const statusName = (s: string) =>
  (({ "ajouté": t("graphPage.addedByYou"), "proposé": t("evidence.proposed"), "confirmé": t("evidence.confirmed"), "rejeté": t("evidence.rejected") }) as Record<string, string>)[s] ?? s;
const map = computed(() => page.value?.neighbors ?? { nodes: [], edges: [] });
</script>
<template>
  <article class="entity-page" :aria-busy="loading">
    <button class="back" @click="emit('back')"><ArrowLeft aria-hidden="true" />{{ backLabel ?? t("graphPage.graph") }}</button>
    <p v-if="issue" class="notice" role="alert">{{ issue }}</p>
    <ThinkingIndicator v-if="loading && !page" :label="t('entityPage.loading')" />
    <template v-if="page">
      <header class="entity-head">
        <div class="node-type" :style="{ color: kindColor(page.node.kind) }">{{ kindOf(page.node.kind)[0] }}</div>
        <h1>{{ page.node.label }}</h1>
        <p v-if="page.aliases.length" class="aliases">{{ t("entityPage.aliases", { names: page.aliases.join(", ") }) }}</p>
        <p class="facts">{{ summaryLine }}</p>
        <div class="entity-actions">
          <button class="control" @click="emit('map', page.node.id)"><MapIcon :size="14" aria-hidden="true" />{{ t("entityPage.showOnMap") }}</button>
          <details v-if="renamable.includes(page.node.kind)" class="node-rename">
            <summary>{{ t("names.renameOrMerge") }}</summary>
            <RenameEntity
              :session="session"
              :space="space"
              :name="page.node.label"
              :kind="page.node.kind"
              :others="renamableOthers"
              @renamed="(name) => emit('renamed', name)"
            />
          </details>
        </div>
      </header>
      <p v-if="last" class="undo" role="status">
        {{ last.label }}
        <button class="control" :disabled="saving" @click="undo"><Undo2 :size="14" aria-hidden="true" />{{ t("common.cancel") }}</button>
      </p>

      <section v-if="page.duplicates?.length" class="twins" aria-labelledby="twins">
        <h2 id="twins">{{ t("entityPage.twins") }}</h2>
        <div v-for="pair in page.duplicates" :key="pair.keep.name + '|' + pair.other.name" class="twin">
          <p>
            <strong>{{ twinOf(pair).name }}</strong> <small>· {{ serverText(pair.reason) }} · {{ t("names.items", { n: twinOf(pair).documents }) }}</small>
          </p>
          <blockquote v-if="twinOf(pair).quote">{{ twinOf(pair).quote!.text }}</blockquote>
          <div class="link-actions">
            <button :disabled="saving" @click="merge(pair, pair.keep, pair.other)">{{ t("entityPage.mergeUnder", { name: pair.keep.name }) }}</button>
            <button :disabled="saving" @click="merge(pair, pair.other, pair.keep)">{{ t("entityPage.mergeUnder", { name: pair.other.name }) }}</button>
            <button :disabled="saving" @click="different(pair)">{{ t("entityPage.different") }}</button>
          </div>
        </div>
        <p class="secondary small">{{ t("entityPage.mergeNote") }}</p>
      </section>

      <div class="entity-grid">
        <div class="entity-main">
          <section aria-labelledby="said">
            <h2 id="said">{{ t("entityPage.said") }}</h2>
            <p v-if="!page.summary.length" class="secondary">{{ t("entityPage.noSentence") }}</p>
            <ol class="said">
              <li v-for="s in page.summary" :key="s.item + s.cid + s.text">
                <blockquote>
                  <template v-for="(part, i) in highlight(s.text, names)" :key="i"><mark v-if="part.hit">{{ part.text }}</mark><template v-else>{{ part.text }}</template></template>
                </blockquote>
                <button class="source-jump" @click="emit('source', s.item, s.cid)">
                  {{ s.title ?? t("entityPage.openItem") }}<template v-if="s.page"> · {{ t("common.page", { n: s.page }) }}</template> <ArrowUpRight aria-hidden="true" />
                </button>
              </li>
            </ol>
            <p class="secondary small">{{ t("entityPage.verbatim") }}</p>
          </section>

          <section aria-labelledby="when">
            <h2 id="when">{{ t("entityPage.timeline") }}</h2>
            <p v-if="!months.length" class="secondary">{{ t("entityPage.noDate") }}</p>
            <div v-for="g in months" :key="g.key" class="month">
              <h3>{{ g.month }}</h3>
              <ol class="timeline">
                <li v-for="m in g.moments" :key="m.type + m.date + m.text" :class="m.type === 'date' ? 'event' : 'deposit'">
                  <time :datetime="m.date">{{ dayOf(m.date, intlLocale) }}</time>
                  <div>
                    <p v-if="m.type === 'date'">{{ m.text }}</p>
                    <p v-else-if="m.titles" class="secondary" :title="m.titles.join('\n')">{{ t("entityPage.citedIn", { text: m.text }) }}</p>
                    <p v-else class="secondary">{{ t("entityPage.citedIn", { text: t("common.quoted", { text: m.text }) }) }}</p>
                    <button class="source-jump" @click="emit('source', m.source.item, m.source.cid ?? undefined)">
                      {{ m.type === "date" ? m.source.title : t("entityPage.open") }}<template v-if="where(m.source)"> · {{ where(m.source) }}</template> <ArrowUpRight aria-hidden="true" />
                    </button>
                  </div>
                </li>
              </ol>
            </div>
          </section>

          <section aria-labelledby="docs">
            <h2 id="docs">{{ t("entityPage.documents") }} <small>{{ page.documents.length }}</small></h2>
            <p v-if="!page.documents.length" class="secondary">{{ t("entityPage.noDocument") }}</p>
            <ul class="docs">
              <li v-for="d in page.documents.slice(0, shownDocs)" :key="d.id">
                <button class="doc" @click="emit('source', d.id, d.quote?.cid)">
                  <component :is="DocIcon(d.kind)" :size="16" />
                  <span class="doc-title">{{ d.title }}</span>
                  <small>{{ dateOf(d.created, intlLocale) }} · {{ t("entityPage.mentions", { n: d.count }) }}</small>
                  <span v-if="d.quote" class="doc-quote">{{ d.quote.text }}</span>
                </button>
              </li>
            </ul>
            <button v-if="page.documents.length > shownDocs" class="control" @click="shownDocs += 12">
              {{ t("names.showMore", { n: page.documents.length - shownDocs }) }}
            </button>
          </section>
        </div>

        <aside class="entity-side">
          <section class="ego" :aria-label="t('entityPage.neighborhood')">
            <GraphCanvas
              v-if="map.nodes.length > 1"
              :nodes="map.nodes"
              :edges="map.edges"
              :selected="page.node.id"
              :memory-key="'entity:' + session + ':' + space + ':' + page.node.id"
              framed
              @select="(id) => id && id !== page!.node.id && emit('open', id)"
            />
            <p v-else class="secondary">{{ t("entityPage.noNeighbor") }}</p>
          </section>

          <section aria-labelledby="links">
            <h2 id="links">{{ t("entityPage.relations") }}</h2>
            <p v-if="!groups.written.length" class="secondary">{{ t("entityPage.noRelation") }}</p>
            <div v-for="r in groups.written" :key="r.source + r.kind + r.target" class="relation">
              <button class="relation-label" @click="emit('open', r.other.id)">
                {{ label(r.source) }} <em>{{ verb(r.kind) }}</em> {{ label(r.target) }}
              </button>
              <div class="link-actions">
                <small :class="{ waiting: r.status === 'proposé' }">{{ statusName(r.status) }}</small>
                <button v-if="r.status === 'proposé'" :disabled="saving" @click="review(r, 'confirmé')"><Check :size="13" aria-hidden="true" />{{ t("common.confirm") }}</button>
                <button v-if="r.status !== 'ajouté'" :disabled="saving" @click="review(r, 'rejeté')"><X :size="13" aria-hidden="true" />{{ t("evidence.reject") }}</button>
                <button v-else :disabled="saving" @click="review(r, 'proposé')">{{ t("common.delete") }}</button>
                <button v-if="r.proofs[0]" class="proof" @click="emit('source', r.proofs[0].item, r.proofs[0].cid)">{{ t("entityPage.source") }} <ArrowUpRight :size="12" aria-hidden="true" /></button>
              </div>
            </div>
            <template v-if="groups.together.length">
              <h3>{{ t("entityPage.together") }}</h3>
              <div class="chips">
                <span v-for="r in groups.together.slice(0, shownTogether)" :key="r.other.id" class="chip-wrap">
                  <button class="chip" @click="emit('open', r.other.id)">
                    <i :style="{ background: kindColor(r.other.kind) }" />{{ r.other.label }}<small>{{ r.count }}</small>
                  </button>
                  <button
                    class="chip-unlink"
                    :disabled="saving"
                    :title="t('graphPage.unlink')"
                    :aria-label="`${t('graphPage.unlink')} ${r.other.label}`"
                    @click="review(r, 'rejeté')"
                  >
                    <X :size="11" aria-hidden="true" />
                  </button>
                </span>
                <button v-if="groups.together.length > shownTogether" class="chip more" @click="shownTogether += 12">
                  +{{ groups.together.length - shownTogether }}
                </button>
              </div>
            </template>
            <form v-if="isGroupNode" class="bulk-team" @submit.prevent>
              <h3>{{ t("graphPage.bulkTeamTitle") }}</h3>
              <div class="bulk-row">
                <input v-model="bulkMembers" :placeholder="t('graphPage.bulkAddMembers')" @keydown.enter.prevent="addBulk(bulkMembers, 'member_of', 'PER', true, () => (bulkMembers = ''))" />
                <button type="button" class="control" :disabled="saving || !bulkMembers.trim()" @click="addBulk(bulkMembers, 'member_of', 'PER', true, () => (bulkMembers = ''))">
                  {{ t("graphPage.bulkAddBtn") }}
                </button>
              </div>
              <div class="bulk-row">
                <input v-model="bulkLeads" :placeholder="t('graphPage.bulkAddLeads')" @keydown.enter.prevent="addBulk(bulkLeads, 'pilote', 'PER', true, () => (bulkLeads = ''))" />
                <button type="button" class="control" :disabled="saving || !bulkLeads.trim()" @click="addBulk(bulkLeads, 'pilote', 'PER', true, () => (bulkLeads = ''))">
                  {{ t("tasks.add") }}
                </button>
              </div>
              <div class="bulk-row">
                <input v-model="bulkParent" list="ep-orgs" :placeholder="t('graphPage.bulkAddParent')" @keydown.enter.prevent="addBulk(bulkParent, 'part_of', 'ORG', false, () => (bulkParent = ''))" />
                <datalist id="ep-orgs"><option v-for="o in orgChoices" :key="o.id" :value="o.label" /></datalist>
                <button type="button" class="control" :disabled="saving || !bulkParent.trim()" @click="addBulk(bulkParent, 'part_of', 'ORG', false, () => (bulkParent = ''))">
                  {{ t("tasks.add") }}
                </button>
              </div>
              <div class="bulk-row">
                <input v-model="bulkProjects" :placeholder="t('graphPage.bulkAddProjects')" @keydown.enter.prevent="addBulk(bulkProjects, 'part_of', 'PROJECT', true, () => (bulkProjects = ''))" />
                <button type="button" class="control" :disabled="saving || !bulkProjects.trim()" @click="addBulk(bulkProjects, 'part_of', 'PROJECT', true, () => (bulkProjects = ''))">
                  {{ t("tasks.add") }}
                </button>
              </div>
            </form>
            <div v-else-if="isPersonNode" class="bulk-team">
              <h3>{{ t("graphPage.bulkTeamTitle") }}</h3>
              <div class="bulk-row">
                <FluidSelect
                  v-model="quickManager"
                  full
                  :placeholder="t('graphPage.bulkQuickManager')"
                  :aria-label="t('graphPage.bulkQuickManager')"
                  :options="personChoices.slice(0, 300).map((n) => ({ value: n.id, label: n.label }))"
                />
                <button type="button" class="control" :disabled="saving || !quickManager" @click="addSingleQuick(quickManager, 'reporte à', () => (quickManager = ''))">
                  {{ t("tasks.add") }}
                </button>
              </div>
              <div class="bulk-row">
                <FluidSelect
                  v-model="quickTeam"
                  full
                  :placeholder="t('graphPage.bulkQuickTeam')"
                  :aria-label="t('graphPage.bulkQuickTeam')"
                  :options="orgChoices.slice(0, 300).map((n) => ({ value: n.id, label: n.label }))"
                />
                <button type="button" class="control" :disabled="saving || !quickTeam" @click="addSingleQuick(quickTeam, 'member_of', () => (quickTeam = ''))">
                  {{ t("tasks.add") }}
                </button>
              </div>
              <div class="bulk-row">
                <FluidSelect
                  v-model="quickLead"
                  full
                  :placeholder="t('graphPage.bulkQuickLead')"
                  :aria-label="t('graphPage.bulkQuickLead')"
                  :options="pathChoices.slice(0, 300).map((n) => ({ value: n.id, label: n.label + ' · ' + kindOf(n.kind)[0] }))"
                />
                <button type="button" class="control" :disabled="saving || !quickLead" @click="addSingleQuick(quickLead, 'responsable', () => (quickLead = ''))">
                  {{ t("tasks.add") }}
                </button>
              </div>
            </div>
            <form class="entity-link-form" @submit.prevent="addEntityLink">
              <div class="entity-link-head">
                <h3>{{ t("graphPage.createLink") }}</h3>
                <button type="button" class="swap-btn" :title="t('graphPage.swapDirection')" @click="linkReverse = !linkReverse">
                  <ArrowLeftRight :size="12" aria-hidden="true" />{{ t("graphPage.swapShort") }}
                </button>
              </div>
              <p class="link-preview">
                <strong>{{ linkReverse ? (linkTarget ? label(linkTarget) : "…") : page.node.label }}</strong>
                <span>{{ verb(linkKind) }}</span>
                <strong>{{ linkReverse ? page.node.label : (linkTarget ? label(linkTarget) : "…") }}</strong>
              </p>
              <div class="quick-relations">
                <button
                  v-for="rel in QUICK_RELATIONS"
                  :key="rel"
                  type="button"
                  class="quick-rel"
                  :class="{ on: linkKind === rel }"
                  @click="linkKind = rel"
                >
                  {{ verb(rel) }}
                </button>
              </div>
              <FluidSelect
                v-model="linkTarget"
                full
                :placeholder="t('graphPage.toEllipsis')"
                :aria-label="t('graphPage.to')"
                :options="pathChoices.slice(0, 400).map((n) => ({ value: n.id, label: n.label + ' · ' + kindOf(n.kind)[0] }))"
              />
              <button class="control" :disabled="saving || !linkTarget">{{ t("tasks.add") }}</button>
            </form>
          </section>

          <section aria-labelledby="ideas">
            <h2 id="ideas"><Sparkles :size="15" aria-hidden="true" />{{ t("entityPage.suggestions") }}</h2>
            <p v-if="!page.suggestions.length" class="secondary">{{ t("entityPage.noSuggestion") }}</p>
            <div v-for="s in page.suggestions" :key="keyOf(s)" class="idea">
              <p>
                <button class="name-link" @click="emit('open', s.source)">{{ label(s.source) }}</button>
                <FluidSelect
                  v-model="chosenKind[keyOf(s)]"
                  :aria-label="t('queue.relationBetween', { a: label(s.source), b: label(s.target) })"
                  :options="[s.kind, ...LINK_CHOICES.filter((c) => c !== s.kind)].map((k) => ({ value: k, label: verb(k) }))"
                />
                <button class="name-link" @click="emit('open', s.target)">{{ label(s.target) }}</button>
              </p>
              <small>{{ serverText(s.reason) }}</small>
              <div class="link-actions">
                <button :disabled="saving" @click="accept(s)"><Link2 :size="13" aria-hidden="true" />{{ t("queue.link") }}</button>
                <button :disabled="saving" @click="refuse(s)"><X :size="13" aria-hidden="true" />{{ t("queue.dismiss") }}</button>
              </div>
            </div>
          </section>

          <section aria-labelledby="route">
            <h2 id="route"><Route :size="15" aria-hidden="true" />{{ t("entityPage.path") }}</h2>
            <form class="path-form" @submit.prevent="findPath">
              <FluidSelect
                v-model="pathTo"
                full
                :placeholder="t('entityPage.choose')"
                :aria-label="t('entityPage.pathTarget')"
                :options="pathChoices.slice(0, 400).map((n) => ({ value: n.id, label: n.label + ' · ' + kindOf(n.kind)[0] }))"
                @change="findPath"
              />
            </form>
            <p v-if="path && !path.found" class="secondary">{{ t("entityPage.noPath") }}</p>
            <ol v-else-if="path" class="path">
              <li v-for="(step, i) in path.steps" :key="i">
                <span>{{ label(step.source) }} <em>{{ verb(step.kind) }}</em> {{ label(step.target) }}</span>
                <button v-if="step.proof" class="proof" @click="emit('source', step.proof.item, step.proof.cid)">{{ t("entityPage.source") }} <ArrowUpRight :size="12" aria-hidden="true" /></button>
              </li>
            </ol>
          </section>
        </aside>
      </div>
    </template>
  </article>
</template>
<style scoped>
.entity-page { margin-top: .2rem; }
.entity-head h1 { font-size: clamp(28px, 4vw, 42px); font-weight: 500; letter-spacing: -.045em; margin: 4px 0 6px; overflow-wrap: anywhere; }
.aliases, .facts { margin: 0 0 .4rem; color: var(--muted); font-size: .9rem; }
.entity-actions { display: flex; flex-wrap: wrap; gap: .8rem; align-items: center; margin: .8rem 0 1.2rem; }
.entity-actions .control { display: inline-flex; gap: .4rem; align-items: center; }
.entity-actions .node-rename { margin: 0; }
.undo { display: flex; gap: .8rem; align-items: center; justify-content: space-between; flex-wrap: wrap; font-size: .88rem;
  padding: .55rem .8rem; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); }
.undo .control { display: inline-flex; gap: .35rem; align-items: center; }
.twins { border: 1px solid light-dark(#f0c4b8, #5a3227); background: light-dark(#fff7f4, #231713); border-radius: 13px; padding: .9rem 1rem; }
.twin { padding: .4rem 0; }
.twin + .twin { border-top: 1px solid var(--line); }
.twin p { margin: 0 0 .25rem; font-size: .92rem; }
.twin small { color: var(--muted); }
.twin blockquote { margin: 0 0 .3rem; padding-left: .7rem; border-left: 2px solid var(--line); color: var(--muted); font-size: .84rem; line-height: 1.5; }
.entity-grid { display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 34%); gap: 1.4rem; align-items: start; }
section { margin-bottom: 1.6rem; }
h2 { display: flex; gap: .45rem; align-items: center; font-size: 1rem; font-weight: 560; letter-spacing: -.02em; margin: 0 0 .7rem; }
h2 small { color: var(--muted); font-weight: 400; font-size: .8rem; }
h3 { font-size: .78rem; text-transform: uppercase; letter-spacing: .08em; color: var(--muted); font-weight: 500; margin: 1rem 0 .5rem; }
.secondary { color: var(--muted); font-size: .86rem; line-height: 1.55; }
.secondary.small { font-size: .76rem; }
.said { list-style: none; padding: 0; margin: 0; display: grid; gap: .7rem; }
.said li { border: 1px solid var(--line); background: var(--panel); border-radius: 12px; padding: .75rem 1rem .3rem; }
.said blockquote { margin: 0; line-height: 1.6; font-size: .94rem; overflow-wrap: anywhere; }
mark { background: light-dark(#fff1c2, #4a3d14); color: inherit; border-radius: 3px; padding: 0 .1em; }
.source-jump svg { width: 13px; height: 13px; }
.month { margin-bottom: .4rem; }
.timeline { list-style: none; margin: 0; padding: 0 0 0 .9rem; border-left: 2px solid var(--line); }
.timeline li { position: relative; display: grid; grid-template-columns: 4.6rem minmax(0, 1fr); gap: .6rem; padding: .35rem 0 .2rem; }
.timeline li::before { content: ""; position: absolute; left: calc(-.9rem - 5px); top: .78rem; width: 8px; height: 8px; border-radius: 50%;
  background: var(--panel); border: 2px solid light-dark(#9a9aa2, #6a6a6a); }
.timeline li.event::before { background: light-dark(#c2508a, #f0b8d2); border-color: transparent; }
.timeline time { font-size: .8rem; color: var(--muted); padding-top: .15rem; font-variant-numeric: tabular-nums; }
.timeline p { margin: 0; font-size: .9rem; line-height: 1.5; overflow-wrap: anywhere; }
.timeline .source-jump { margin: 2px 0 4px; font-size: .76rem; }
.docs { list-style: none; padding: 0; margin: 0 0 .6rem; display: grid; gap: .45rem; }
.doc { width: 100%; text-align: left; display: grid; grid-template-columns: 18px minmax(0, 1fr) auto; column-gap: .6rem; row-gap: .15rem; align-items: center;
  padding: .6rem .8rem; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); transition: border-color .15s; }
.doc:hover { border-color: light-dark(#bdbdc4, #474747); }
.doc svg { color: var(--muted); }
.doc-title { font-weight: 520; font-size: .9rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.doc small { color: var(--muted); font-size: .74rem; white-space: nowrap; }
.doc-quote { grid-column: 2 / 4; color: var(--muted); font-size: .8rem; line-height: 1.45; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
.entity-side > section { border: 1px solid var(--line); background: var(--panel); border-radius: 13px; padding: .9rem 1rem; }
.ego { position: relative; height: 280px; padding: 0 !important; overflow: hidden;
  background-image: radial-gradient(light-dark(#e2e2e5, #303030) 1px, transparent 1px); background-size: 18px 18px; }
.ego .secondary { padding: 1rem; }
.relation { border-top: 1px solid var(--line); padding: .55rem 0; font-size: .86rem; line-height: 1.45; }
.relation:first-of-type { border-top: 0; }
.relation-label { text-align: left; }
.relation-label em { color: var(--muted); font-style: normal; }
.link-actions { display: flex; flex-wrap: wrap; gap: .3rem .7rem; align-items: center; margin-top: .3rem; font-size: .78rem; }
.link-actions small { color: var(--muted); }
.link-actions small.waiting { color: var(--warm); }
.link-actions button { display: inline-flex; gap: .25rem; align-items: center; text-decoration: underline; text-underline-offset: 2px; }
.link-actions button:disabled { opacity: .45; }
.proof { display: inline-flex; gap: .2rem; align-items: center; color: var(--muted); font-size: .76rem; }
.chips { display: flex; flex-wrap: wrap; gap: .35rem; }
.chip-wrap { display: inline-flex; align-items: center; border: 1px solid var(--line); border-radius: 999px; overflow: hidden; }
.chip-wrap .chip { border: 0; border-radius: 0; padding-right: .35rem; }
.chip-unlink { display: inline-flex; align-items: center; justify-content: center; padding: .2rem .4rem .2rem .2rem; color: var(--muted); }
.chip-unlink:hover { color: inherit; background: var(--hover, light-dark(#efeff1, #222)); }
.chip { display: inline-flex; gap: .35rem; align-items: center; padding: .25rem .55rem; border: 1px solid var(--line); border-radius: 999px; font-size: .78rem; }
.chip i { width: 7px; height: 7px; border-radius: 50%; }
.chip small { color: var(--muted); font-size: .7rem; }
.chip:hover { background: var(--hover, light-dark(#efeff1, #222)); }
.entity-link-form { margin-top: 1rem; padding-top: .8rem; border-top: 1px solid var(--line); display: grid; gap: .45rem; }
.bulk-team { margin-top: 1rem; padding-top: .8rem; border-top: 1px solid var(--line); display: grid; gap: .45rem; }
.bulk-team h3 { margin: 0 0 .2rem; }
.bulk-row { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: .4rem; align-items: center; }
.bulk-row input { width: 100%; min-width: 0; background: light-dark(#ffffff, #121212); border: 1px solid var(--line); border-radius: 7px; padding: .4rem .55rem; color: inherit; font: inherit; font-size: .8rem; }
.entity-link-head { display: flex; align-items: center; justify-content: space-between; gap: .5rem; }
.entity-link-head h3 { margin: 0; }
.swap-btn { display: inline-flex; align-items: center; gap: .25rem; font-size: .72rem; color: var(--muted); padding: .18rem .4rem; border: 1px solid var(--line); border-radius: 7px; }
.swap-btn:hover { color: inherit; }
.link-preview { margin: 0; font-size: .8rem; color: var(--muted); display: flex; flex-wrap: wrap; gap: .3rem; align-items: center; }
.link-preview strong { color: inherit; font-weight: 540; }
.quick-relations { display: flex; flex-wrap: wrap; gap: .3rem; }
.quick-rel { padding: .2rem .48rem; border: 1px solid var(--line); border-radius: 999px; font-size: .74rem; color: var(--muted); }
.quick-rel:hover, .quick-rel.on { background: light-dark(#efeff1, #282828); border-color: light-dark(#9a9aa2, #6f6f6f); color: inherit; }
.idea { border-top: 1px solid var(--line); padding: .6rem 0; }
.idea:first-of-type { border-top: 0; }
.idea p { margin: 0 0 .2rem; display: flex; flex-wrap: wrap; gap: .35rem; align-items: center; font-size: .88rem; }
.name-link { font-weight: 540; text-decoration: underline; text-decoration-color: var(--line); text-underline-offset: 3px; }
.name-link:hover { text-decoration-color: currentColor; }
.idea small { color: var(--muted); font-size: .76rem; }
select { background: light-dark(#ffffff, #121212); border: 1px solid var(--line); border-radius: 7px; padding: .2rem .35rem; color: inherit; font: inherit; font-size: .8rem; max-width: 100%; }
.path-form select { width: 100%; padding: .4rem; }
.path { margin: .6rem 0 0; padding-left: 1.1rem; font-size: .84rem; line-height: 1.5; }
.path em { color: var(--muted); font-style: normal; }
.path li { margin-bottom: .3rem; }
@media (max-width: 860px) {
  .entity-grid { grid-template-columns: 1fr; }
}
@media (max-width: 520px) {
  .doc { grid-template-columns: 18px minmax(0, 1fr); }
  .doc small { grid-column: 2; }
  .doc-quote { grid-column: 2; }
}
</style>
