<script lang="ts">
// Les positions survivent aux changements d'écran : la carte ne se réorganise pas toute seule.
type Spot = { x: number; y: number; fx?: number | null; fy?: number | null };
const memory = new Map<string, Map<string, Spot>>();
</script>
<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, triggerRef, watch } from "vue";
import {
  forceSimulation,
  forceLink,
  forceManyBody,
  forceCollide,
  forceX,
  forceY,
  type Simulation,
  type SimulationNodeDatum,
} from "d3-force";
import { ZoomIn, ZoomOut, Focus, Shuffle } from "@lucide/vue";
import { verb, kindColor, type GraphNode, type GraphEdge } from "./relations";
import { t } from "./i18n";

type Point = GraphNode & SimulationNodeDatum & { x: number; y: number };
type Link = { source: Point; target: Point; kind: string; key: string };
const props = defineProps<{
  nodes: GraphNode[];
  edges: Pick<GraphEdge, "source" | "target" | "kind">[];
  selected: string;
  memoryKey: string;
  labels?: boolean;
  /** Petite carte : elle prend la forme de sa case, ses noms gardent la même taille à l'écran,
   *  et elle se recadre quand de nouveaux points arrivent. */
  framed?: boolean;
}>();
const emit = defineEmits<{ select: [string] }>();

const WIDTH = 680,
  HEIGHT = 410;
const points = shallowRef<Point[]>([]),
  links = shallowRef<Link[]>([]),
  zoom = ref(1),
  pan = ref({ x: 0, y: 0 }),
  svg = ref<SVGSVGElement>(),
  world = ref<SVGGElement>();
// Une petite carte compte en pixels de sa case ; la grande garde son dessin fixe.
const view = shallowRef({ w: WIDTH, h: HEIGHT });
const size = new ResizeObserver(([entry]) => {
  const { width, height } = entry.contentRect;
  if (!props.framed || width < 40 || height < 40) return;
  view.value = { w: width, h: height };
  fit();
});
watch(svg, (element) => {
  size.disconnect();
  if (element) size.observe(element);
});
let simulation: Simulation<Point, undefined> | undefined;
let opened = false;

function spots() {
  let m = memory.get(props.memoryKey);
  if (!m) memory.set(props.memoryKey, (m = new Map()));
  return m;
}
function remember() {
  const m = spots();
  for (const p of points.value) m.set(p.id, { x: p.x, y: p.y, fx: p.fx, fy: p.fy });
}
function redraw() {
  triggerRef(points);
  triggerRef(links);
}
function build() {
  simulation?.stop();
  const known = spots();
  const next = props.nodes.map((n, i) => {
    const old = known.get(n.id);
    // Position de départ en spirale pour les nouveaux venus.
    const angle = i * 2.4,
      radius = 14 * Math.sqrt(i + 1);
    return { ...n, ...(old ?? { x: radius * Math.cos(angle), y: radius * Math.sin(angle) }) } as Point;
  });
  const at = new Map(next.map((p) => [p.id, p]));
  const drawn = props.edges
    .filter((e) => at.has(e.source) && at.has(e.target))
    .map((e) => ({ source: at.get(e.source)!, target: at.get(e.target)!, kind: e.kind, key: e.source + e.kind + e.target }));
  const fresh = next.filter((p) => !known.has(p.id)).length;
  points.value = next;
  links.value = drawn;
  simulation = forceSimulation(next)
    .force("link", forceLink<Point, { source: Point; target: Point }>(drawn.map((l) => ({ source: l.source, target: l.target }))).distance(105).strength(0.25))
    .force("repel", forceManyBody().strength(-320))
    .force("collision", forceCollide(38))
    .force("x", forceX().strength(0.05))
    .force("y", forceY().strength(0.09))
    .on("tick", redraw)
    .stop();
  if (fresh === next.length) {
    simulation.tick(300);
    fit();
  } else if (props.framed) {
    if (fresh) simulation.alpha(0.3).tick(200);
    fit();
  } else {
    if (fresh) simulation.alpha(0.15).restart();
    if (!opened) fit();
  }
  opened = true;
  remember();
  redraw();
}
// Seul un changement de points ou de liens recalcule la carte, jamais une sélection.
watch(
  () => props.memoryKey + "|" + props.nodes.map((n) => n.id + n.label).join() + "|" + props.edges.map((e) => e.source + e.kind + e.target).join(),
  build,
  { immediate: true },
);
onBeforeUnmount(() => {
  size.disconnect();
  remember();
  simulation?.stop();
});

function fit() {
  if (!points.value.length) return;
  const xs = points.value.map((p) => p.x),
    ys = points.value.map((p) => p.y);
  const [l, r, t, b] = [Math.min(...xs) - 60, Math.max(...xs) + 60, Math.min(...ys) - 30, Math.max(...ys) + 45];
  zoom.value = Math.min(1.5, view.value.w / (r - l), view.value.h / (b - t));
  pan.value = { x: (-(l + r) / 2) * zoom.value, y: (-(t + b) / 2) * zoom.value };
}
function reorganise() {
  for (const p of points.value) p.fx = p.fy = null;
  simulation?.alpha(0.8).tick(220);
  fit();
  remember();
  redraw();
}
/** Coordonnées de l'écran vers celles d'un élément SVG. */
function local(element: SVGGraphicsElement, x: number, y: number) {
  const matrix = element.getScreenCTM();
  return matrix ? new DOMPoint(x, y).matrixTransform(matrix.inverse()) : new DOMPoint();
}
function magnify(by: number, about = new DOMPoint(0, 0)) {
  const next = Math.min(4, Math.max(0.25, zoom.value * by));
  const ratio = next / zoom.value;
  pan.value = { x: about.x - (about.x - pan.value.x) * ratio, y: about.y - (about.y - pan.value.y) * ratio };
  zoom.value = next;
}
function wheel(ev: WheelEvent) {
  if (svg.value) magnify(ev.deltaY < 0 ? 1.12 : 1 / 1.12, local(svg.value, ev.clientX, ev.clientY));
}

let drag: { node?: Point; x: number; y: number; start: DOMPoint; pan: { x: number; y: number }; moved: boolean } | undefined;
function down(ev: PointerEvent, node?: Point) {
  if (!svg.value || ev.button !== 0) return;
  drag = { node, x: ev.clientX, y: ev.clientY, start: local(svg.value, ev.clientX, ev.clientY), pan: { ...pan.value }, moved: false };
  svg.value.setPointerCapture(ev.pointerId);
}
function move(ev: PointerEvent) {
  if (!drag || !svg.value) return;
  if (!drag.moved && Math.hypot(ev.clientX - drag.x, ev.clientY - drag.y) < 4) return;
  const started = !drag.moved;
  drag.moved = true;
  if (drag.node && world.value) {
    const to = local(world.value, ev.clientX, ev.clientY);
    drag.node.fx = drag.node.x = to.x;
    drag.node.fy = drag.node.y = to.y;
    if (started) simulation?.alphaTarget(0.25).restart();
    redraw();
  } else {
    const to = local(svg.value, ev.clientX, ev.clientY);
    pan.value = { x: drag.pan.x + to.x - drag.start.x, y: drag.pan.y + to.y - drag.start.y };
  }
}
function up() {
  if (!drag) return;
  const { node, moved } = drag;
  drag = undefined;
  if (!moved) emit("select", node ? (props.selected === node.id ? "" : node.id) : "");
  else if (node) {
    // Le point reste là où il a été posé.
    simulation?.alphaTarget(0);
    remember();
  }
}

const near = computed(() => {
  if (!props.selected) return undefined;
  const ids = new Set([props.selected]);
  for (const l of links.value)
    if (l.source.id === props.selected) ids.add(l.target.id);
    else if (l.target.id === props.selected) ids.add(l.source.id);
  return ids;
});
// Petite carte vue de loin : les points restent visibles, et seuls les plus reliés gardent leur nom.
// Zoomer, survoler ou choisir un point fait revenir les autres.
const crowded = computed(() => !!props.framed && points.value.length > 40 && zoom.value < 0.6);
const main = computed(() => {
  const degree = new Map<string, number>();
  for (const l of links.value) for (const id of [l.source.id, l.target.id]) degree.set(id, (degree.get(id) ?? 0) + 1);
  return new Set([...degree].sort((a, b) => b[1] - a[1]).slice(0, 12).map(([id]) => id));
});
const dot = (base: number) => (props.framed ? Math.max(base, (base / 2) / zoom.value) : base);
const touches = (l: Link) => l.source.id === props.selected || l.target.id === props.selected;
const short = (s: string) => (s.length > 22 ? s.slice(0, 20) + "…" : s);
</script>
<template>
  <div class="canvas">
    <svg
      ref="svg"
      :viewBox="`${-view.w / 2} ${-view.h / 2} ${view.w} ${view.h}`"
      :class="{ framed }"
      :style="{ '--zoom': zoom }"
      role="group"
      :aria-label="t('canvas.label')"
      @wheel.prevent="wheel"
      @pointerdown="down($event)"
      @pointermove="move"
      @pointerup="up"
      @pointercancel="drag = undefined"
    >
      <g ref="world" :transform="`translate(${pan.x} ${pan.y}) scale(${zoom})`">
        <g v-for="l in links" :key="l.key" :class="{ dim: near && !touches(l) }">
          <line
            :x1="l.source.x"
            :y1="l.source.y"
            :x2="l.target.x"
            :y2="l.target.y"
            :class="{ weak: l.kind === 'together' || l.kind === 'mentions', together: l.kind === 'together', lit: touches(l) }"
          />
          <text
            v-if="l.kind !== 'together' && l.kind !== 'mentions' && (labels || touches(l))"
            class="edge"
            :x="(l.source.x + l.target.x) / 2"
            :y="(l.source.y + l.target.y) / 2 - 3"
            text-anchor="middle"
          >{{ verb(l.kind) }}</text>
        </g>
        <g
          v-for="p in points"
          :key="p.id"
          class="node"
          :class="{ dim: near && !near.has(p.id), chosen: selected === p.id, unnamed: crowded && !main.has(p.id) && !near?.has(p.id) }"
          :transform="`translate(${p.x} ${p.y})`"
          role="button"
          tabindex="0"
          :aria-label="p.label"
          :aria-pressed="selected === p.id"
          @pointerdown.stop="down($event, p)"
          @keydown.enter.prevent="emit('select', p.id)"
          @keydown.space.prevent="emit('select', p.id)"
        >
          <title>{{ p.label }}</title>
          <circle class="halo" :r="dot(15)" :fill="kindColor(p.kind)" />
          <circle :r="dot(selected === p.id ? 8 : 6)" :fill="kindColor(p.kind)" />
          <text y="21" text-anchor="middle">{{ short(p.label) }}</text>
        </g>
      </g>
    </svg>
    <div class="map-tools">
      <button type="button" :aria-label="t('canvas.zoomIn')" :title="t('canvas.zoomIn')" @click="magnify(1.25)"><ZoomIn :size="16" aria-hidden="true" /></button>
      <button type="button" :aria-label="t('canvas.zoomOut')" :title="t('canvas.zoomOut')" @click="magnify(0.8)"><ZoomOut :size="16" aria-hidden="true" /></button>
      <button type="button" :aria-label="t('canvas.fit')" :title="t('canvas.fit')" @click="fit"><Focus :size="16" aria-hidden="true" /></button>
      <button type="button" :aria-label="t('canvas.reorganise')" :title="t('canvas.reorganise')" @click="reorganise"><Shuffle :size="16" aria-hidden="true" /></button>
    </div>
  </div>
</template>
<style scoped>
.canvas { position: relative; width: 100%; height: 100%; min-height: inherit; }
.canvas > svg { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; cursor: grab; user-select: none; }
.canvas > svg:active { cursor: grabbing; }
line { stroke: light-dark(#9a9aa2, #7c7c7c); stroke-width: 1.5; }
line.weak { stroke: light-dark(#cfcfd4, #4c4c4c); stroke-width: 1.1; }
line.together { stroke-dasharray: 4 4; }
line.lit { stroke: light-dark(#1a1a1e, #dedede); }
text { font-size: 11px; font-weight: 500; fill: light-dark(#1a1a1e, #e2e2e2); stroke: light-dark(#ffffff, #171717); stroke-width: 3px; paint-order: stroke; pointer-events: none; }
text.edge { font-size: 9px; fill: light-dark(#62626a, #a0a0a0); }
.node { cursor: grab; outline: none; }
.node .halo { opacity: 0.1; }
.node:hover .halo, .node:focus-visible .halo, .node.chosen .halo { opacity: 0.35; }
.dim { opacity: 0.22; }
/* Vu en entier, un gros graphe est très réduit : les noms rapetissent un peu, jusqu’à 7 px à l’écran. */
.framed text { font-size: calc(clamp(7px, 18px * var(--zoom), 11px) / var(--zoom)); stroke-width: calc(3px / var(--zoom)); }
.node.unnamed:not(:hover):not(:focus-visible) text { display: none; }
.framed text.edge { font-size: calc(10px / var(--zoom)); }
</style>
