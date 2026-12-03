<script setup lang="ts">
import ThinkingIndicator from "./ThinkingIndicator.vue";
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { ArrowLeft, ArrowUpRight, Lock, RefreshCw, Sparkles, Waypoints } from "@lucide/vue";
import GraphCanvas from "./GraphCanvas.vue";
import { call, day, type Item } from "./api";
import { kindColor, mapOf, verb, type GraphEdge, type GraphNode } from "./relations";
import { t, errorText, intlLocale, serverText } from "./i18n";
import { entityLabel } from "./entityText";

type Line = { text: string; source: string; cid: number; title: string };
type Page = { notes: string; summary: Line[]; summaryAt: number | null; stale: boolean };
type Fact = {
  id: number;
  item: string;
  title: string;
  kind: string;
  review: string;
  quote: string;
  cid: number | null;
  fields: { subject: string; value: string; date?: string; actor?: string; recipient?: string; due?: string; state?: string };
};
const props = defineProps<{
  session: string;
  space: string;
  name: string;
  isolated: boolean;
  items: Item[];
  revision: number;
}>();
const emit = defineEmits<{ source: [string, number?]; home: []; graph: []; review: [] }>();
const page = ref<Page>({ notes: "", summary: [], summaryAt: null, stale: false }),
  facts = ref<Fact[]>([]),
  nodes = ref<GraphNode[]>([]),
  edges = ref<GraphEdge[]>([]),
  notes = ref(""),
  savedNotes = ref(""),
  selected = ref(""),
  issue = ref(""),
  noteState = ref(""),
  summarizing = ref(false),
  loading = ref(true),
  updated = ref("");
let version = 0;
function api<T>(op: string, args: Record<string, unknown> = {}) {
  return call<T>(op, { session: props.session, space: props.space || null, ...args });
}
async function load() {
  const stamp = ++version;
  try {
    const [p, f, g] = await Promise.all([
      api<Page>("page"),
      api<Fact[]>("facts"),
      api<{ nodes: GraphNode[]; edges: GraphEdge[] }>("graph"),
    ]);
    if (stamp !== version) return;
    page.value = p;
    // Une saisie en cours n'est jamais remplacée par un rafraîchissement.
    if (notes.value === savedNotes.value) notes.value = savedNotes.value = p.notes;
    facts.value = f;
    nodes.value = g.nodes;
    edges.value = g.edges;
    issue.value = "";
    updated.value = new Date().toLocaleTimeString(intlLocale.value, { hour: "2-digit", minute: "2-digit" });
  } catch (e) {
    if (stamp === version) issue.value = errorText(e);
  } finally {
    if (stamp === version) loading.value = false;
  }
}
// L'indexation avance par petits lots : on attend une pause avant de tout relire.
let timer: ReturnType<typeof setTimeout> | undefined;
watch(() => [props.session, props.space], load, { immediate: true });
watch(
  () => [props.revision, props.items.length],
  () => {
    clearTimeout(timer);
    timer = setTimeout(() => void load(), 1200);
  },
);
onBeforeUnmount(() => {
  clearTimeout(timer);
  if (notes.value !== savedNotes.value) void saveNotes();
  version++;
});
async function summarize() {
  summarizing.value = true;
  issue.value = "";
  try {
    page.value = await api<Page>("page_summarize");
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    summarizing.value = false;
  }
}
async function saveNotes() {
  if (notes.value === savedNotes.value) return;
  const value = notes.value;
  try {
    await api("page_notes", { notes: value, base: savedNotes.value });
    savedNotes.value = value;
    noteState.value = t("notes.saved");
  } catch (e) {
    noteState.value = errorText(e);
  }
}

const map = computed(() => mapOf(nodes.value, edges.value));
const label = (id: string) => nodes.value.find((n) => n.id === id)?.label ?? id;
const around = computed(() => map.value.links.filter((e) => e.source === selected.value || e.target === selected.value));

const open = computed(() =>
  facts.value
    .filter((f) => f.kind === "engagement" && f.review !== "rejeté" && !["fait", "annulé"].includes(f.fields.state ?? ""))
    .sort((a, b) => (a.fields.due || "~").localeCompare(b.fields.due || "~")),
);
const changes = computed(() => {
  const groups = new Map<string, Fact[]>();
  for (const f of facts.value) {
    if (f.kind === "engagement" || f.review === "rejeté") continue;
    const key = f.kind + " · " + (f.fields.subject || f.title);
    groups.set(key, [...(groups.get(key) ?? []), f]);
  }
  return [...groups.entries()]
    .filter(([, rows]) => new Set(rows.map((r) => r.fields.value)).size > 1)
    .map(([title, rows]) => {
      const sorted = [...rows].sort((a, b) => (a.fields.date || "~").localeCompare(b.fields.date || "~"));
      const dates = sorted.map((r) => r.fields.date);
      // Deux valeurs à la même date se contredisent ; à des dates différentes, c'est peut-être une évolution.
      const conflict = dates.some((d, i) => d && sorted.some((r, j) => j !== i && r.fields.date === d && r.fields.value !== sorted[i].fields.value));
      return { title, rows: sorted, kind: conflict ? t("overview.contradiction") : dates.some((d) => !d) ? t("evidence.toCheck") : t("evidence.change") };
    });
});
const unread = computed(() => props.items.filter((i) => i.status !== "ready" || i.error));
const proposedLinks = computed(() => edges.value.filter((e) => e.status === "proposé").length);
const proposedFacts = computed(() => facts.value.filter((f) => f.review === "proposé").length);
const show = (f: Fact) => f.cid && emit("source", f.item, f.cid);
const reviewName = (r: string) => (({ "proposé": t("evidence.proposed"), "confirmé": t("evidence.confirmed"), "rejeté": t("evidence.rejected") }) as Record<string, string>)[r] ?? r;
const stateName = (s: string) => (({ "à faire": t("evidence.stateTodo"), "fait": t("evidence.stateDone"), "annulé": t("evidence.stateCancelled"), "sans information": t("evidence.stateUnknown") }) as Record<string, string>)[s] ?? s;
</script>
<template>
  <main class="overview">
    <button class="back" @click="emit('home')"><ArrowLeft aria-hidden="true" />{{ t("overview.home") }}</button>
    <div class="eyeline">{{ t("app.overview") }}<template v-if="updated"> · {{ t("overview.readAt", { time: updated }) }}</template></div>
    <h1>{{ name }} <Lock v-if="isolated" class="title-lock" :size="22" role="img" :aria-label="t('overview.isolatedSpace')" /></h1>
    <p v-if="unread.length" class="notice">{{ t("overview.unread", { n: unread.length }) }}</p>
    <p v-if="issue" class="notice" role="alert">{{ issue }}</p>
    <ThinkingIndicator v-if="loading" :label="t('overview.loading')" />
    <template v-else>
      <section class="card">
        <header>
          <h2>{{ t("overview.brief") }}</h2>
          <button class="control" :disabled="summarizing || !items.length" @click="summarize">
            <RefreshCw v-if="page.summary.length" :size="14" aria-hidden="true" /><Sparkles v-else :size="14" aria-hidden="true" />
            {{ summarizing ? t("overview.writing") : page.summary.length ? t("overview.refresh") : t("overview.summarize") }}
          </button>
        </header>
        <p v-if="page.stale" class="secondary">{{ t("overview.stale") }}</p>
        <p v-for="(l, i) in page.summary" :key="i">
          {{ l.text }}
          <button class="source-jump" @click="emit('source', l.source, l.cid)">{{ l.title }} <ArrowUpRight aria-hidden="true" /></button>
        </p>
        <p class="secondary">
          <template v-if="page.summary.length">{{ t("overview.summaryOf", { day: day(page.summaryAt ?? 0) }) }} </template>{{ t("overview.summaryScope") }}
        </p>
      </section>

      <section class="card">
        <header>
          <h2>{{ t("overview.map") }}</h2>
          <button class="control" @click="emit('graph')"><Waypoints :size="14" aria-hidden="true" />{{ t("overview.exploreGraph") }}</button>
        </header>
        <p v-if="!map.points.length" class="secondary">{{ t("overview.noMap") }}</p>
        <template v-else>
          <div class="mini-map">
            <GraphCanvas
              :nodes="map.points"
              :edges="map.links"
              :selected="selected"
              :memory-key="'overview:' + session + ':' + space"
              labels
              @select="selected = $event"
            />
          </div>
          <p class="secondary legend">
            <i :style="{ background: kindColor('ROLE') }" aria-hidden="true" />{{ entityLabel("ROLE") }} <i :style="{ background: kindColor('PROJECT') }" aria-hidden="true" />{{ entityLabel("PROJECT") }} <i :style="{ background: kindColor('PER') }" aria-hidden="true" />{{ entityLabel("PER") }} <i :style="{ background: kindColor('ORG') }" aria-hidden="true" />{{ entityLabel("ORG") }} ·
            {{ t("overview.legend") }}
          </p>
          <details v-for="e in around" :key="e.source + e.kind + e.target">
            <summary>{{ label(e.source) }} <em>{{ verb(e.kind) }}</em> {{ label(e.target) }}<small v-if="e.status"> · {{ reviewName(e.status) }}</small></summary>
            <button v-for="p in e.proofs" :key="p.cid" class="proof" @click="emit('source', p.item, p.cid)">{{ p.text.slice(0, 220) }}</button>
          </details>
        </template>
      </section>

      <section class="card">
        <header><h2>{{ t("overview.followUp") }}</h2></header>
        <p v-if="!open.length" class="secondary">{{ t("overview.noCommitments") }}</p>
        <button v-for="f in open" :key="f.id" class="row" :disabled="!f.cid" @click="show(f)">
          <strong>{{ f.fields.actor || f.fields.subject || t("evidence.unknownActor") }}</strong> {{ f.fields.value }}
          <small>{{ t("evidence.due", { due: f.fields.due || t("evidence.unknown") }) }} · {{ stateName(f.fields.state || "sans information") }} · {{ reviewName(f.review) }}</small>
        </button>
      </section>

      <section class="card">
        <header><h2>{{ t("overview.changed") }}</h2></header>
        <p v-if="!changes.length" class="secondary">{{ t("overview.noChanges") }}</p>
        <div v-for="g in changes" :key="g.title">
          <h3>{{ g.title }} <small>{{ g.kind }}</small></h3>
          <button v-for="f in g.rows" :key="f.id" class="row" :disabled="!f.cid" @click="show(f)">
            <strong>{{ f.fields.value }}</strong>
            <small>{{ f.fields.date || t("evidence.unknownDate") }} · {{ f.title }} · {{ reviewName(f.review) }}</small>
          </button>
        </div>
      </section>

      <section class="card">
        <header><h2>{{ t("evidence.toCheck") }}</h2></header>
        <p class="secondary">{{ t("overview.proposed", { facts: proposedFacts, links: proposedLinks }) }}</p>
        <button class="control" @click="emit('review')">{{ t("overview.openReview") }}</button>
        <button v-for="i in unread.slice(0, 20)" :key="i.id" class="row" @click="emit('source', i.id)">
          <strong>{{ i.title }}</strong>
          <small>{{ i.error ? serverText(i.error) : i.status === "pending" ? t("overview.waitingRead") : i.status }}</small>
        </button>
        <p v-if="unread.length > 20" class="secondary">{{ t("overview.andMore", { n: unread.length - 20 }) }}</p>
      </section>

      <section class="card">
        <header><h2>{{ t("overview.myNotes") }}</h2><small role="status">{{ notes !== savedNotes ? t("overview.modified") : noteState }}</small></header>
        <textarea v-model="notes" rows="6" maxlength="100000" :aria-label="t('overview.myNotesLabel')" :placeholder="t('overview.myNotesPlaceholder')" @blur="saveNotes"></textarea>
      </section>
    </template>
  </main>
</template>
<style scoped>
.overview{width:min(52rem,100%);margin:0 auto;padding:1.5rem 1.2rem 4rem;overflow-y:auto}
.overview h1{display:flex;gap:.6rem;align-items:center}
.card{border:1px solid var(--line);border-radius:14px;padding:1rem 1.2rem;margin:1rem 0}
.card header{display:flex;justify-content:space-between;align-items:center;gap:.8rem;flex-wrap:wrap}
.card h2{font-size:1rem;margin:0}
.card h3{font-size:.92rem;margin:1rem 0 .2rem;text-transform:capitalize}
.card h3 small{color:var(--muted);font-weight:400;margin-left:.5rem;text-transform:none}
.row,.proof{display:block;width:100%;text-align:left;padding:.55rem .6rem;border-radius:8px}
.row:hover,.proof:hover{background:light-dark(#efeff1, #242424)}
.row small{display:block;color:var(--muted)}
.proof{color:var(--muted)}
textarea{width:100%;resize:vertical;background:light-dark(#ffffff, #171717);border:1px solid var(--line);border-radius:10px;padding:.8rem;margin-top:.8rem;color:inherit;font:inherit}
.title-lock{flex:none;color:var(--muted)}
.mini-map{height:360px;margin-top:.8rem;border-radius:10px;background:light-dark(#ffffff, #171717)}
.legend i{display:inline-block;width:.6rem;height:.6rem;border-radius:50%;margin:0 .25rem 0 .5rem}
summary{cursor:pointer;padding:.35rem 0}
</style>
