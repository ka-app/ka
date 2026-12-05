<script lang="ts">
// Les positions survivent aux changements d'écran : la carte ne se réorganise pas toute seule.
type Spot = { x: number; y: number; fx?: number | null; fy?: number | null };
const memory = new Map<string, Map<string, Spot>>();
</script>
<script setup lang="ts">
// La grande carte du graphe, dessinée sur un canevas : des milliers de points restent fluides.
// Tirer un point le fixe, tirer le fond déplace la vue, la molette zoome, un double-clic ouvre la page de l'entité.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  forceCollide,
  forceLink,
  forceManyBody,
  forceSimulation,
  forceX,
  forceY,
  type Simulation,
  type SimulationNodeDatum,
} from "d3-force";
import { Focus, Pause, Play, Shuffle, ZoomIn, ZoomOut } from "@lucide/vue";
import { FORMER_RELATIONS, GROUP_RELATIONS, kindColor, verb, type GraphEdge, type GraphNode } from "./relations";
import { light } from "./theme";
import { t } from "./i18n";
import { between, centerOn, DASH_LIMIT, declutter, fitView, hit, labelled, neighbourhood, radiusOf, zoomAt, type Box, type View } from "./forceGraph";

type Node = GraphNode & { rank?: number };
type Point = Node & SimulationNodeDatum & { x: number; y: number; r: number; rank: number };
type Link = { source: Point; target: Point; kind: string; status: string };

const props = defineProps<{
  nodes: Node[];
  edges: Pick<GraphEdge, "source" | "target" | "kind" | "status">[];
  selected: string;
  memoryKey: string;
  /** Les points à mettre en avant (résultats d'une recherche). */
  marked?: Set<string>;
}>();
const emit = defineEmits<{ select: [string]; open: [string] }>();

const box = ref<HTMLDivElement>(),
  canvas = ref<HTMLCanvasElement>(),
  hovered = ref<Point>(),
  tip = ref({ x: 0, y: 0 }),
  running = ref(true);
let points: Point[] = [],
  links: Link[] = [],
  byId = new Map<string, Point>(),
  near = new Map<string, Set<string>>(),
  view: View = { k: 1, x: 0, y: 0 },
  size = { w: 0, h: 0, dpr: 1 },
  simulation: Simulation<Point, undefined> | undefined,
  frame = 0,
  flight = 0,
  opened = false;
const calm = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

// ---------- Couleurs : les mêmes teintes que les étiquettes des textes, lues dans le thème courant ----------
const probe = ref<HTMLSpanElement>();
let palette = new Map<string, string>();
const ink = { text: "#e2e2e2", halo: "#171717", line: "#7c7c7c", weak: "#4c4c4c", lit: "#dedede", warm: "#f4a590", muted: "#a0a0a0" };
function resolve(css: string) {
  if (!probe.value) return "#888";
  probe.value.style.color = "";
  probe.value.style.color = css;
  return getComputedStyle(probe.value).color || "#888";
}
function readColors() {
  palette = new Map();
  ink.text = resolve("light-dark(#1a1a1e, #e2e2e2)");
  ink.halo = resolve("light-dark(#ffffff, #171717)");
  ink.line = resolve("light-dark(#9a9aa2, #7c7c7c)");
  ink.weak = resolve("light-dark(#d6d6db, #3f3f3f)");
  ink.lit = resolve("light-dark(#1a1a1e, #dedede)");
  ink.warm = resolve("var(--warm)");
  ink.muted = resolve("light-dark(#62626a, #a0a0a0)");
  draw();
}
const colorOf = (kind: string) => {
  let c = palette.get(kind);
  if (!c) palette.set(kind, (c = resolve(kindColor(kind))));
  return c;
};

// ---------- Mise en place ----------
function spots() {
  let m = memory.get(props.memoryKey);
  if (!m) memory.set(props.memoryKey, (m = new Map()));
  return m;
}
function remember() {
  const m = spots();
  for (const p of points) m.set(p.id, { x: p.x, y: p.y, fx: p.fx, fy: p.fy });
}
function build() {
  simulation?.stop();
  const known = spots();
  const degree = new Map<string, number>();
  for (const e of props.edges) for (const id of [e.source, e.target]) degree.set(id, (degree.get(id) ?? 0) + 1);
  points = props.nodes.map((n, i) => {
    const old = known.get(n.id);
    const angle = i * 2.4,
      radius = 12 * Math.sqrt(i + 1);
    return {
      ...n,
      rank: n.rank ?? 0,
      r: radiusOf(n.kind, n.rank, degree.get(n.id)),
      ...(old ?? { x: radius * Math.cos(angle), y: radius * Math.sin(angle) }),
    } as Point;
  });
  byId = new Map(points.map((p) => [p.id, p]));
  links = props.edges
    .filter((e) => byId.has(e.source) && byId.has(e.target) && e.source !== e.target)
    .map((e) => ({ source: byId.get(e.source)!, target: byId.get(e.target)!, kind: e.kind, status: e.status ?? "" }));
  near = neighbourhood(props.edges);
  const fresh = points.filter((p) => !known.has(p.id)).length;
  const crowd = points.length;
  simulation = forceSimulation(points)
    .force(
      "link",
      forceLink<Point, Link>(links)
        .distance((l) => {
          const base = l.kind === "together" ? 95 : l.kind === "mentions" ? 60 : GROUP_RELATIONS.has(l.kind) ? 54 : 74;
          return base + (l.source.r + l.target.r);
        })
        .strength((l) =>
          l.kind === "together" || l.kind === "mentions" ? 0.08 : GROUP_RELATIONS.has(l.kind) ? 0.55 : 0.35,
        ),
    )
    .force("repel", forceManyBody<Point>().strength((p) => -60 - 18 * p.r).distanceMax(crowd > 600 ? 300 : 600).theta(0.95))
    .force("collision", forceCollide<Point>((p) => p.r + 4).iterations(1))
    .force("x", forceX<Point>().strength(crowd > 300 ? 0.04 : 0.06))
    .force("y", forceY<Point>().strength(crowd > 300 ? 0.06 : 0.09))
    .alphaDecay(0.03)
    .on("tick", schedule)
    .on("end", () => {
      remember();
      running.value = false;
    })
    .stop();
  // Une première mise en place hors écran évite le « big bang » ; la suite se règle sous les yeux.
  if (fresh === points.length) {
    simulation.tick(Math.min(300, Math.round(60000 / Math.max(crowd, 1))));
    if (size.w) view = fitView(points, size.w, size.h);
    simulation.alpha(0.12);
  } else if (fresh) {
    simulation.alpha(0.25);
  } else {
    simulation.alpha(0.02);
  }
  if (!opened && size.w) view = fitView(points, size.w, size.h);
  opened = opened || !!size.w;
  if (running.value && !calm) simulation.restart();
  else {
    simulation.tick(60);
    remember();
  }
  schedule();
}
watch(
  () => props.memoryKey + "|" + props.nodes.map((n) => n.id + n.label).join() + "|" + props.edges.map((e) => e.source + e.kind + e.target + e.status).join(),
  build,
);

// ---------- Dessin ----------
function schedule() {
  if (!frame) frame = requestAnimationFrame(draw);
}
const focusSet = computed(() => {
  const id = hovered.value?.id || props.selected;
  if (!id) return undefined;
  return new Set([id, ...(near.get(id) ?? [])]);
});
function draw() {
  frame = 0;
  const c = canvas.value?.getContext("2d");
  if (!c || !size.w) return;
  const { w, h, dpr } = size;
  c.setTransform(dpr, 0, 0, dpr, 0, 0);
  c.clearRect(0, 0, w, h);
  c.setTransform(dpr * view.k, 0, 0, dpr * view.k, dpr * view.x, dpr * view.y);
  const lit = focusSet.value;
  const chosen = props.selected;
  const marked = props.marked?.size ? props.marked : undefined;
  // Ce qui sort de l'écran n'est pas dessiné.
  const [l, t] = [-view.x / view.k - 40, -view.y / view.k - 40];
  const [r, b] = [(w - view.x) / view.k + 40, (h - view.y) / view.k + 40];
  const inside = (p: Point) => p.x > l && p.x < r && p.y > t && p.y < b;

  // Liens : pointillés pour « cités ensemble », corail pour ce qui attend un oui, plein pour le confirmé.
  const px = 1 / view.k;
  // Halos discrets autour des groupes (organisations / projets) qui regroupent au moins 2 membres.
  const clusters = new Map<Point, Point[]>();
  for (const e of links) {
    if (!GROUP_RELATIONS.has(e.kind)) continue;
    const group = e.target.kind === "ORG" || e.target.kind === "PROJECT" ? e.target : e.source.kind === "ORG" || e.source.kind === "PROJECT" ? e.source : undefined;
    const member = group === e.target ? e.source : e.target;
    if (!group || member.kind === "DOC") continue;
    let list = clusters.get(group);
    if (!list) clusters.set(group, (list = []));
    if (!list.includes(member)) list.push(member);
  }
  for (const [group, members] of clusters) {
    if (members.length < 2) continue;
    let cx = group.x, cy = group.y;
    for (const m of members) { cx += m.x; cy += m.y; }
    cx /= members.length + 1;
    cy /= members.length + 1;
    let radius = Math.hypot(group.x - cx, group.y - cy) + group.r + 18;
    for (const m of members) {
      radius = Math.max(radius, Math.hypot(m.x - cx, m.y - cy) + m.r + 18);
    }
    if (radius > 420) continue;
    const color = colorOf(group.kind);
    const dimmed = !!lit && !lit.has(group.id) && !members.some((m) => lit.has(m.id));
    c.save();
    c.beginPath();
    c.arc(cx, cy, radius, 0, Math.PI * 2);
    c.fillStyle = color;
    c.globalAlpha = dimmed ? 0.025 : 0.075;
    c.fill();
    c.strokeStyle = color;
    c.globalAlpha = dimmed ? 0.06 : 0.22;
    c.lineWidth = 1.2 * px;
    c.setLineDash([5 * px, 4 * px]);
    c.stroke();
    c.restore();
  }
  // Les liens sont regroupés par style : un seul tracé par groupe, même avec des milliers de liens.
  const about = hovered.value?.id || chosen;
  const buckets = new Map<string, { alpha: number; color: string; width: number; dash: number[]; on: boolean; segs: Link[] }>();
  const seen = links.filter((e) => inside(e.source) || inside(e.target));
  const dashes = seen.length <= DASH_LIMIT;
  for (const e of seen) {
    const on = !!about && (e.source.id === about || e.target.id === about);
    const weak = e.kind === "together" || e.kind === "mentions";
    const former = FORMER_RELATIONS.has(e.kind);
    const proposed = e.status === "proposé";
    const key = `${on}|${weak}|${former}|${proposed}|${e.kind === "together"}`;
    let bucket = buckets.get(key);
    if (!bucket)
      buckets.set(
        key,
        (bucket = {
          on,
          alpha: lit && !on ? 0.12 : former ? 0.55 : weak ? 0.7 : 0.9,
          color: on ? ink.lit : former ? ink.muted : proposed ? ink.warm : weak ? ink.weak : ink.line,
          width: (on ? 1.8 : weak || former ? 0.95 : 1.35) * px,
          dash: !dashes && !on ? [] : e.kind === "together" ? [4 * px, 4 * px] : former ? [6 * px, 4 * px] : proposed ? [7 * px, 3 * px] : [],
          segs: [],
        }),
      );
    bucket.segs.push(e);
  }
  // Les liens allumés passent par-dessus les autres.
  for (const bucket of [...buckets.values()].sort((a, b) => Number(a.on) - Number(b.on))) {
    c.globalAlpha = bucket.alpha;
    c.strokeStyle = bucket.color;
    c.lineWidth = bucket.width;
    c.setLineDash(bucket.dash);
    // Un trait par lien : le moteur de dessin a un chemin rapide pour les segments simples.
    for (const e of bucket.segs) {
      c.beginPath();
      c.moveTo(e.source.x, e.source.y);
      c.lineTo(e.target.x, e.target.y);
      c.stroke();
    }
  }
  c.setLineDash([]);
  c.globalAlpha = 1;

  // Points : un remplissage par couleur et par intensité.
  const fills = new Map<string, Point[]>();
  for (const p of points) {
    if (!inside(p)) continue;
    const dim = (lit && !lit.has(p.id)) || (marked && !marked.has(p.id));
    const key = (dim ? "d" : "n") + p.kind;
    let list = fills.get(key);
    if (!list) fills.set(key, (list = []));
    list.push(p);
  }
  for (const [key, list] of fills) {
    const color = colorOf(key.slice(1));
    const dim = key[0] === "d";
    // Le halo du point choisi, survolé ou trouvé.
    const ringed = list.filter((p) => p.id === chosen || p.id === hovered.value?.id || marked?.has(p.id));
    c.fillStyle = color;
    if (ringed.length) {
      c.globalAlpha = dim ? 0.18 : 0.28;
      for (const p of ringed) {
        c.beginPath();
        c.arc(p.x, p.y, p.r + 7, 0, Math.PI * 2);
        c.fill();
      }
    }
    // Un disque par point, pour la même raison : un cercle seul se dessine vite.
    c.globalAlpha = dim ? 0.18 : 1;
    for (const p of list) {
      c.beginPath();
      c.arc(p.x, p.y, p.id === chosen ? p.r + 2 : p.r, 0, Math.PI * 2);
      c.fill();
    }
  }
  // Un point fixé à la main porte un petit anneau.
  c.globalAlpha = 1;
  c.strokeStyle = ink.text;
  c.lineWidth = 1.2 * px;
  for (const p of points) {
    if (p.fx == null || !inside(p)) continue;
    c.beginPath();
    c.arc(p.x, p.y, p.r, 0, Math.PI * 2);
    c.stroke();
  }

  // Noms : taille constante à l'écran, et seulement ceux qui tiennent à cette échelle.
  const always = new Set<string>();
  if (lit) for (const id of lit) always.add(id);
  if (marked) for (const id of marked) always.add(id);
  const names = labelled(points.filter(inside), view.k, always);
  c.font = `500 ${11.5 * px}px "Inter Variable", Inter, sans-serif`;
  c.textAlign = "center";
  c.textBaseline = "top";
  c.lineJoin = "round";
  c.lineWidth = 3.5 * px;
  c.strokeStyle = ink.halo;
  c.fillStyle = ink.text;
  // Les noms qui se chevaucheraient cèdent la place aux plus importants ; ceux qui sont allumés passent d'abord.
  const short = (label: string) => (label.length > 28 ? label.slice(0, 26) + "…" : label);
  const candidates = points
    .filter((p) => names.has(p.id) && inside(p))
    .sort((a, b) => Number(always.has(b.id)) - Number(always.has(a.id)) || b.rank - a.rank || b.r - a.r);
  const boxes: Box[] = candidates.map((p) => {
    const w = widthOf(c, short(p.label));
    return { id: p.id, x: p.x * view.k + view.x - w / 2 - 2, y: (p.y + p.r) * view.k + view.y + 3, w: w + 4, h: 15 };
  });
  // Sur une petite carte, tous les noms restent : un léger chevauchement se lit encore.
  const kept = boxes.length > 40 ? declutter(boxes) : new Set(boxes.map((b) => b.id));
  for (const p of candidates) {
    if (!kept.has(p.id) && !always.has(p.id)) continue;
    const dim = (lit && !lit.has(p.id)) || (marked && !marked.has(p.id));
    c.globalAlpha = dim ? 0.35 : 1;
    const label = short(p.label);
    const y = p.y + p.r + 4 * px;
    c.strokeText(label, p.x, y);
    c.fillText(label, p.x, y);
  }
  // Le verbe des liens du point choisi ou survolé.
  if (about && view.k > 0.45) {
    c.font = `400 ${9.5 * px}px "Inter Variable", Inter, sans-serif`;
    c.fillStyle = ink.muted;
    c.globalAlpha = 1;
    for (const e of links) {
      if (e.kind === "together" || e.kind === "mentions" || (e.source.id !== about && e.target.id !== about)) continue;
      const [x, y] = [(e.source.x + e.target.x) / 2, (e.source.y + e.target.y) / 2 - 6 * px];
      c.strokeText(verb(e.kind), x, y);
      c.fillText(verb(e.kind), x, y);
    }
  }
  c.globalAlpha = 1;
}

// La largeur d'un nom à l'écran ne change qu'avec la police : on la mesure une fois.
const widths = new Map<string, number>();
function widthOf(c: CanvasRenderingContext2D, label: string) {
  let w = widths.get(label);
  if (w === undefined) {
    const font = c.font;
    c.font = `500 11.5px "Inter Variable", Inter, sans-serif`;
    w = c.measureText(label).width;
    c.font = font;
    widths.set(label, w);
  }
  return w;
}

// ---------- Taille du canevas ----------
let observer: ResizeObserver | undefined;
function resize() {
  const el = box.value,
    cv = canvas.value;
  if (!el || !cv) return;
  const { width, height } = el.getBoundingClientRect();
  if (width < 10 || height < 10) return;
  const dpr = Math.min(2.5, window.devicePixelRatio || 1);
  const first = !size.w;
  // On garde le même centre quand la case change de taille.
  if (!first) view = { ...view, x: view.x + (width - size.w) / 2, y: view.y + (height - size.h) / 2 };
  size = { w: width, h: height, dpr };
  cv.width = Math.round(width * dpr);
  cv.height = Math.round(height * dpr);
  cv.style.width = width + "px";
  cv.style.height = height + "px";
  if (first) {
    view = fitView(points, width, height);
    opened = true;
  }
  draw();
}
let themeWatch: MutationObserver | undefined;
onMounted(() => {
  readColors();
  observer = new ResizeObserver(resize);
  if (box.value) observer.observe(box.value);
  themeWatch = new MutationObserver(readColors);
  themeWatch.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "class", "style"] });
  build();
  resize();
});
watch(light, () => requestAnimationFrame(readColors));
onBeforeUnmount(() => {
  observer?.disconnect();
  themeWatch?.disconnect();
  cancelAnimationFrame(frame);
  cancelAnimationFrame(flight);
  remember();
  simulation?.stop();
});

// ---------- Caméra ----------
function fly(to: View) {
  cancelAnimationFrame(flight);
  if (calm) {
    view = to;
    draw();
    return;
  }
  const from = view,
    start = performance.now();
  const step = (now: number) => {
    const t = Math.min(1, (now - start) / 420);
    view = between(from, to, t);
    draw();
    if (t < 1) flight = requestAnimationFrame(step);
  };
  flight = requestAnimationFrame(step);
}
function fit() {
  fly(fitView(points, size.w, size.h));
}
function magnify(by: number) {
  fly(zoomAt(view, size.w / 2, size.h / 2, by));
}
function reorganise() {
  for (const p of points) p.fx = p.fy = null;
  running.value = true;
  simulation?.alpha(0.9).restart();
  setTimeout(fit, 900);
}
function toggleRun() {
  running.value = !running.value;
  if (running.value) simulation?.alpha(Math.max(simulation.alpha(), 0.3)).restart();
  else {
    simulation?.stop();
    remember();
  }
}
// Un point choisi ailleurs (liste, recherche) vient au centre s'il est hors de vue.
watch(
  () => props.selected,
  (id) => {
    const p = id ? byId.get(id) : undefined;
    schedule();
    if (!p || !size.w) return;
    const sx = p.x * view.k + view.x,
      sy = p.y * view.k + view.y;
    const margin = 80;
    if (sx < margin || sy < margin || sx > size.w - margin || sy > size.h - margin || view.k < 0.5) fly(centerOn(view, p, size.w, size.h));
  },
);
watch(() => props.marked, schedule);

// ---------- Souris, doigt et clavier ----------
let drag: { node?: Point; sx: number; sy: number; view: View; moved: boolean; id: number } | undefined;
let lastTap = { id: "", at: 0 };
const local = (ev: { clientX: number; clientY: number }) => {
  const rect = canvas.value!.getBoundingClientRect();
  return { x: ev.clientX - rect.left, y: ev.clientY - rect.top };
};
function down(ev: PointerEvent) {
  if (ev.button !== 0 || !canvas.value) return;
  const at = local(ev);
  drag = { node: hit(points, view, at.x, at.y), sx: at.x, sy: at.y, view: { ...view }, moved: false, id: ev.pointerId };
  canvas.value.setPointerCapture(ev.pointerId);
  cancelAnimationFrame(flight);
}
function move(ev: PointerEvent) {
  const at = local(ev);
  if (!drag) {
    const found = hit(points, view, at.x, at.y);
    if (found?.id !== hovered.value?.id) {
      hovered.value = found;
      schedule();
    }
    tip.value = at;
    return;
  }
  if (!drag.moved && Math.hypot(at.x - drag.sx, at.y - drag.sy) < 4) return;
  const started = !drag.moved;
  drag.moved = true;
  if (drag.node) {
    drag.node.fx = drag.node.x = (at.x - view.x) / view.k;
    drag.node.fy = drag.node.y = (at.y - view.y) / view.k;
    if (started && simulation) {
      running.value = true;
      simulation.alphaTarget(0.2).restart();
    }
    tip.value = at;
    schedule();
  } else {
    view = { ...drag.view, x: drag.view.x + at.x - drag.sx, y: drag.view.y + at.y - drag.sy };
    schedule();
  }
}
function up() {
  if (!drag) return;
  const { node, moved } = drag;
  drag = undefined;
  if (moved) {
    simulation?.alphaTarget(0);
    remember();
    return;
  }
  const now = performance.now();
  // Deux touches rapprochées sur le même point : on ouvre sa page.
  if (node && lastTap.id === node.id && now - lastTap.at < 380) {
    emit("open", node.id);
    lastTap = { id: "", at: 0 };
    return;
  }
  lastTap = { id: node?.id ?? "", at: now };
  emit("select", node ? (props.selected === node.id ? "" : node.id) : "");
}
function wheel(ev: WheelEvent) {
  const at = local(ev);
  // Pavé tactile : le pincement arrive avec ctrlKey et de petits pas.
  const step = ev.ctrlKey ? Math.exp(-ev.deltaY * 0.01) : Math.exp(-Math.sign(ev.deltaY) * Math.min(Math.abs(ev.deltaY), 120) * 0.0016);
  cancelAnimationFrame(flight);
  view = zoomAt(view, at.x, at.y, step);
  schedule();
}
function leave() {
  if (hovered.value) {
    hovered.value = undefined;
    schedule();
  }
}
function unpin() {
  const p = props.selected ? byId.get(props.selected) : undefined;
  if (!p) return;
  p.fx = p.fy = null;
  simulation?.alpha(0.2).restart();
  remember();
}
function key(ev: KeyboardEvent) {
  const pan = 60;
  const moves: Record<string, [number, number]> = { ArrowLeft: [pan, 0], ArrowRight: [-pan, 0], ArrowUp: [0, pan], ArrowDown: [0, -pan] };
  if (moves[ev.key]) {
    view = { ...view, x: view.x + moves[ev.key][0], y: view.y + moves[ev.key][1] };
    schedule();
  } else if (ev.key === "+" || ev.key === "=") magnify(1.3);
  else if (ev.key === "-") magnify(1 / 1.3);
  else if (ev.key === "0") fit();
  else if (ev.key === "Escape") emit("select", "");
  else if (ev.key === "Enter" && props.selected) emit("open", props.selected);
  else return;
  ev.preventDefault();
}
const degreeOf = (id: string) => near.get(id)?.size ?? 0;
const pinned = computed(() => {
  void props.selected;
  void hovered.value;
  return !!(props.selected && byId.get(props.selected)?.fx != null);
});
</script>
<template>
  <div ref="box" class="force-graph">
    <span ref="probe" class="probe" aria-hidden="true" />
    <canvas
      ref="canvas"
      tabindex="0"
      role="application"
      aria-roledescription="carte"
      :aria-label="t('map.label')"
      :class="{ pointing: !!hovered }"
      @pointerdown="down"
      @pointermove="move"
      @pointerup="up"
      @pointercancel="drag = undefined"
      @pointerleave="leave"
      @wheel.prevent="wheel"
      @keydown="key"
    />
    <div v-if="hovered" class="tip" :style="{ left: tip.x + 14 + 'px', top: tip.y + 12 + 'px' }" role="tooltip">
      <i :style="{ background: colorOf(hovered.kind) }" />
      <strong>{{ hovered.label }}</strong>
      <small>{{ degreeOf(hovered.id) }} lien{{ degreeOf(hovered.id) > 1 ? "s" : "" }} · double-clic pour la page</small>
    </div>
    <div class="map-tools">
      <button type="button" :aria-label="t('map.zoomIn')" :title="t('map.zoomIn')" @click="magnify(1.3)"><ZoomIn :size="16" /></button>
      <button type="button" :aria-label="t('map.zoomOut')" :title="t('map.zoomOut')" @click="magnify(1 / 1.3)"><ZoomOut :size="16" /></button>
      <button type="button" :aria-label="t('map.fit')" :title="t('map.fit')" @click="fit"><Focus :size="16" /></button>
      <button type="button" :aria-label="running ? t('map.freezeLabel') : t('map.animateLabel')" :title="running ? t('map.freeze') : t('map.animate')" @click="toggleRun">
        <Pause v-if="running" :size="16" /><Play v-else :size="16" />
      </button>
      <button type="button" :aria-label="t('map.reorganize')" :title="t('map.reorganize')" @click="reorganise"><Shuffle :size="16" /></button>
    </div>
    <button v-if="pinned" type="button" class="unpin control" @click="unpin">{{ t("map.unpin") }}</button>
  </div>
</template>
<style scoped>
.force-graph { position: absolute; inset: 0; overflow: hidden; }
.probe { position: absolute; width: 0; height: 0; overflow: hidden; }
canvas { position: absolute; inset: 0; touch-action: none; cursor: grab; outline: none; border-radius: inherit; }
canvas:active { cursor: grabbing; }
canvas.pointing { cursor: pointer; }
canvas:focus-visible { box-shadow: inset 0 0 0 2px light-dark(#1a1a1e66, #ffffff55); }
.tip { position: absolute; z-index: 3; pointer-events: none; display: grid; grid-template-columns: auto 1fr; column-gap: .45rem; align-items: center;
  max-width: 260px; padding: .45rem .65rem; border: 1px solid var(--line); border-radius: 9px; background: var(--panel);
  box-shadow: 0 6px 22px light-dark(#0000001a, #00000066); font-size: .82rem; }
.tip i { width: 8px; height: 8px; border-radius: 50%; }
.tip strong { font-weight: 560; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tip small { grid-column: 2; color: var(--muted); font-size: .72rem; }
.unpin { position: absolute; left: 12px; bottom: 12px; font-size: .78rem; }
</style>
