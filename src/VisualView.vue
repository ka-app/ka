<script setup lang="ts">
// Un visuel vérifié : chaque ligne porte sa source. Ce que Coffre n'a pas retrouvé n'est pas dessiné.
import { computed } from "vue";
import { ArrowLeft, ChartColumn, GanttChart, Table2 } from "@lucide/vue";
import ThinkingIndicator from "./ThinkingIndicator.vue";
import type { Hit, Visual, VisualKind } from "./api";
import { t, serverText } from "./i18n";

const props = defineProps<{ ask: { kind: VisualKind; request: string; where: string }; visual?: Visual; busy: string }>();
const emit = defineEmits<{ back: []; shape: [VisualKind]; source: [Hit, MouseEvent] }>();
const shapes = computed((): [VisualKind, string, typeof Table2][] => [
  ["table", t("app.shapeTable"), Table2],
  ["timeline", t("app.shapeTimeline"), GanttChart],
  ["bars", t("app.shapeBars"), ChartColumn],
]);
const highest = computed(() => Math.max(0, ...(props.visual?.rows.map((r) => r.number ?? 0) ?? [])) || 1);
const sheet = (hit: Hit) => hit.title + (hit.page ? " · " + t("common.page", { n: hit.page }) : "");
</script>
<template>
  <main class="reading visual-page">
    <button class="back" @click="emit('back')"><ArrowLeft aria-hidden="true" />{{ t("app.backToField") }}</button>
    <div class="eyeline">{{ t("visual.eyeline", { where: ask.where }) }}</div>
    <h1>{{ ask.request }}</h1>
    <div v-fluid="{ items: 'button', selected: '[aria-pressed=true]' }" class="shapes" role="group" :aria-label="t('visual.shape')">
      <button v-for="[kind, label, icon] in shapes" :key="kind" class="control" :aria-pressed="(visual?.kind ?? ask.kind) === kind" :disabled="!!busy" @click="emit('shape', kind)">
        <component :is="icon" :size="14" aria-hidden="true" />{{ label }}
      </button>
    </div>
    <ThinkingIndicator v-if="busy" :label="busy" />
    <template v-if="visual">
      <p v-if="visual.note" class="note" role="status">{{ serverText(visual.note) }}</p>
      <section v-if="visual.rows.length" class="card" :aria-label="visual.title">
        <h2>{{ visual.title }}</h2>
        <table v-if="visual.kind === 'table'">
          <thead>
            <tr><th>{{ visual.labelHead }}</th><th>{{ visual.valueHead }}</th><th>{{ t("visual.source") }}</th></tr>
          </thead>
          <tbody>
            <tr v-for="(r, i) in visual.rows" :key="i" :style="{ '--i': i }">
              <td>{{ r.label }}</td>
              <td>{{ r.value }}</td>
              <td><button class="cite" :aria-label="t('visual.openSourceOf', { label: r.label })" :title="sheet(visual.hits[r.index!])" @click="emit('source', visual.hits[r.index!], $event)">{{ r.index! + 1 }}</button></td>
            </tr>
          </tbody>
        </table>
        <ol v-else-if="visual.kind === 'timeline'">
          <li v-for="(r, i) in visual.rows" :key="i" :style="{ '--i': i }">
            <b>{{ r.value }}</b>
            <span>{{ r.label }}</span>
            <button class="cite" :aria-label="t('visual.openSourceOf', { label: r.label })" :title="sheet(visual.hits[r.index!])" @click="emit('source', visual.hits[r.index!], $event)">{{ r.index! + 1 }}</button>
          </li>
        </ol>
        <div v-else class="bars">
          <div v-for="(r, i) in visual.rows" :key="i" class="bar" :style="{ '--i': i }">
            <span class="name">{{ r.label }}</span>
            <span class="track" aria-hidden="true"><i :style="{ width: ((r.number ?? 0) / highest) * 100 + '%' }"></i></span>
            <span class="value">{{ r.value }}</span>
            <button class="cite" :aria-label="t('visual.openSourceOf', { label: r.label })" :title="sheet(visual.hits[r.index!])" @click="emit('source', visual.hits[r.index!], $event)">{{ r.index! + 1 }}</button>
          </div>
        </div>
        <p v-if="visual.missing.length" class="missing">{{ t("visual.missing", { list: visual.missing.join(" · ") }) }}</p>
      </section>
      <p v-else class="note" role="status">{{ t("visual.nothing") }}</p>
      <details v-if="visual.rejected.length" class="scope-details">
        <summary>{{ t("visual.rejected", { n: visual.rejected.length }) }}</summary>
        <p v-for="(r, i) in visual.rejected" :key="i">
          {{ r.label }} : {{ r.value }}
          <button v-if="r.index !== null" class="cite" :aria-label="t('app.openSource', { n: r.index + 1 })" @click="emit('source', visual.hits[r.index], $event)">{{ r.index + 1 }}</button>
        </p>
      </details>
      <p class="quiet">
        {{ t("visual.prepared", { passages: visual.read.passages, documents: visual.read.documents }) }}<template v-if="visual.read.total > visual.read.passages">{{ t("visual.outOf", { n: visual.read.total }) }}</template>.
        {{ t("visual.checkScope") }}
      </p>
    </template>
  </main>
</template>
<style scoped>
.shapes .control[aria-pressed="true"]{color:var(--fg)}
.note{margin:0 0 12px;padding:9px 12px;border-radius:10px;font-size:13px;background:color-mix(in srgb,var(--warm) 13%,transparent);color:var(--warm)}
.card{padding:18px 20px;border:1px solid var(--hairline);border-radius:16px;background:var(--surface-2);margin-bottom:14px}
.card h2{margin:0 0 14px;font-size:1rem;overflow-wrap:anywhere}
tr,li,.bar{animation:arrive 260ms ease-out both;animation-delay:calc(var(--i,0) * 45ms)}
@keyframes arrive{from{opacity:0;translate:0 6px}}
table{width:100%;border-collapse:collapse;font-size:.92rem}
th,td{padding:10px 6px;text-align:left;vertical-align:top;overflow-wrap:anywhere}
th{padding-top:0;font-size:.76rem;font-weight:400;color:var(--muted)}
td{border-top:1px solid var(--hairline)}
th:last-child,td:last-child{width:1%;text-align:right;white-space:nowrap}
tbody tr:hover{background:var(--hover)}
ol{list-style:none;margin:0;padding:0}
li{position:relative;display:grid;grid-template-columns:minmax(80px,max-content) minmax(0,1fr) auto;gap:14px;align-items:center;padding:11px 0 11px 22px}
li::before{content:"";position:absolute;left:2px;top:50%;width:9px;height:9px;translate:0 -50%;border-radius:50%;background:var(--warm)}
li:not(:last-child)::after{content:"";position:absolute;left:6px;top:calc(50% + 6px);bottom:calc(-50% + 6px);width:1px;background:var(--border)}
li b{font-weight:600}
li span{overflow-wrap:anywhere}
.bar{display:grid;grid-template-columns:minmax(90px,28%) minmax(0,1fr) auto auto;gap:12px;align-items:center;padding:7px 0;font-size:.92rem}
.name{overflow-wrap:anywhere}
.track{height:14px}
.track i{display:block;height:100%;min-width:3px;border-radius:0 4px 4px 0;background:light-dark(#3f73c4,#93b8f4);animation:grow 520ms cubic-bezier(.25,1,.5,1) both;animation-delay:calc(var(--i,0) * 45ms);transform-origin:left}
@keyframes grow{from{scale:0 1}}
.value{font-variant-numeric:tabular-nums;white-space:nowrap}
.missing{margin:14px 0 0;padding-top:10px;border-top:1px solid var(--hairline);font-size:.84rem;color:var(--warm)}
@media(max-width:640px){.bar{grid-template-columns:minmax(0,1fr) auto auto}.track{grid-column:1 / -1;order:4}}
@media(prefers-reduced-motion:reduce){tr,li,.bar,.track i{animation:none}}
</style>
