<script setup lang="ts">
// Trou noir en caractères derrière le champ de dépôt : une seule couleur, lent, en retrait.
import { onBeforeUnmount, onMounted, ref } from "vue";

const canvas = ref<HTMLCanvasElement>();
const SPEED = 0.2; // vitesse du disque : volontairement lente
const FRAME = 1000 / 24;
const PULL = 1.2; // durée de l'aspiration, en secondes
const CELL_W = 6.8,
  CELL_H = 8.4,
  TILT = -0.155;
const COS = Math.cos(TILT),
  SIN = Math.sin(TILT);
const LEVELS = [0.22, 0.38, 0.56, 0.76, 1];
const RAMP = ["·", ".", ":", "-", "~", "=", "+", "*", "°"];

type Dust = { angle: number; radius: number; fall: number; squash: number; glyph: string };
const dust = (anywhere = false): Dust => ({
  angle: Math.random() * Math.PI * 2,
  radius: anywhere ? 0.2 + Math.random() * 0.85 : 0.8 + Math.random() * 0.3,
  fall: 0.025 + Math.random() * 0.03,
  squash: 0.14 + Math.random() * 0.16,
  glyph: RAMP[Math.floor(Math.random() * 5)],
});
const ambient = Array.from({ length: 16 }, () => dust(true));
type Piece = { glyph: string; t: number; angle: number; radius: number; turns: number };
let pieces: Piece[] = [],
  wave = -1,
  time = 8,
  frame = 0,
  last = 0;
const still = window.matchMedia("(prefers-reduced-motion: reduce)");

/** À l'envoi : les lettres spiralent vers le centre, sans attendre la fin de l'enregistrement. */
function absorb(label: string) {
  if (still.matches) return;
  if (canvas.value) canvas.value.dataset.sent = String(performance.now());
  const letters = [...label.replace(/\s+/g, "")].slice(0, 22);
  pieces = letters.map((glyph, i) => ({
    glyph,
    t: -i * 0.015,
    angle: Math.PI + (Math.random() - 0.5) * 0.7,
    radius: 60 + Math.random() * 80,
    turns: 1.2 + Math.random() * 0.6,
  }));
}
defineExpose({ absorb });

const smooth = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const bell = (x: number, width: number) => Math.exp(-(x * x) / width);

function draw(dt: number) {
  const el = canvas.value;
  const ctx = el?.getContext("2d");
  if (!el || !ctx) return;
  const W = el.clientWidth,
    H = el.clientHeight,
    dpr = Math.min(devicePixelRatio || 1, 2);
  if (!W || !H) return;
  if (el.width !== Math.round(W * dpr) || el.height !== Math.round(H * dpr)) {
    el.width = Math.round(W * dpr);
    el.height = Math.round(H * dpr);
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, W, H);
  ctx.font = "500 10px ui-monospace, Consolas, monospace";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  // La couleur suit le thème : elle vient de la propriété CSS « color » du canvas.
  ctx.fillStyle = getComputedStyle(el).color;

  const cx = W / 2,
    cy = H / 2;
  const core = Math.min(15, H * 0.2),
    reach = Math.min(230, W * 0.36),
    aspect = Math.min(24, H * 0.3) / reach;
  const buckets: [string, number, number][][] = LEVELS.map(() => []);
  const put = (glyph: string, x: number, y: number, light: number) => {
    const level = Math.min(LEVELS.length - 1, Math.floor(light * LEVELS.length));
    buckets[level].push([glyph, x, y]);
  };

  for (let y = cy % CELL_H; y < H; y += CELL_H) {
    for (let x = cx % CELL_W; x < W; x += CELL_W) {
      const dx = x - cx,
        dy = y - cy,
        r = Math.hypot(dx, dy);
      const u = dx * COS - dy * SIN,
        v = dx * SIN + dy * COS;
      const flat = v / aspect,
        rd = Math.hypot(u, flat),
        norm = Math.max(0.08, rd / reach);
      const side = 1 - (0.28 * u) / (Math.abs(u) + 52);
      if (r < core * 0.96) {
        // Seule une mince bande passe devant le cœur vide.
        const band = bell(v - 1.6, 14) * (0.62 + 0.38 * Math.sin(u * 0.22 - time * 2)) * side;
        if (band > 0.3) put(band > 0.7 ? "=" : "-", x, y, band * 0.9);
        continue;
      }
      let disk = 0;
      if (rd <= reach * 1.18) {
        const theta = Math.atan2(flat, u),
          orbit = time * (1.15 / Math.pow(norm, 0.72));
        const filament =
          0.56 +
          0.28 * Math.sin(theta * 2 - Math.log(norm + 0.09) * 4.8 - orbit * 0.85) +
          0.16 * Math.cos(theta * 4 - Math.log(norm + 0.12) * 7.2 - orbit * 1.15);
        const thick = 5.5 + 11.5 * bell(rd - reach * 0.35, (reach * 0.5) ** 2);
        disk =
          smooth(core * 0.85, core * 1.38, rd) *
          bell(rd - core * 1.55, (reach * 0.52) ** 2) *
          bell(v, thick * thick) *
          filament *
          side;
      }
      const angle = Math.atan2(dy, dx);
      const ring = bell(r - core - 2, 4.2) * (0.8 + 0.2 * Math.sin(angle * 5 - time * 1.4));
      const lens =
        bell(r - core - 6, 28) *
        Math.pow(Math.abs(dy) / (r + 0.001), 1.55) *
        (0.45 + 0.27 * Math.sin(angle * 3 - time));
      const wavefront = wave < 0 ? 0 : Math.max(0, 1 - Math.abs(r - wave) / 18) * (1 - wave / reach);
      const light = Math.min(1, Math.max(disk, ring, lens) + wavefront * 0.6);
      if (light < 0.1) continue;
      put(RAMP[Math.min(RAMP.length - 1, Math.floor(light * RAMP.length))], x, y, light * 0.96);
    }
  }

  const snap = (value: number, origin: number, cell: number) => origin + Math.round((value - origin) / cell) * cell;
  const orbiting = (radius: number, angle: number, squash: number, glyph: string, light: number) => {
    const u = Math.cos(angle) * radius,
      v = Math.sin(angle) * radius * squash;
    const x = cx + u * COS + v * SIN,
      y = cy - u * SIN + v * COS;
    if (Math.hypot(x - cx, y - cy) > core * 0.94) put(glyph, snap(x, cx, CELL_W), snap(y, cy, CELL_H), light);
  };
  for (const p of ambient) {
    p.angle += (0.14 + 0.1 / (p.radius + 0.18)) * dt;
    p.radius -= p.fall * dt;
    if (p.radius <= (core * 1.05) / reach) Object.assign(p, dust());
    orbiting(p.radius * reach, p.angle, p.squash, p.glyph, 0.5);
  }
  for (const p of pieces) {
    p.t += dt;
    if (p.t < 0) continue;
    const done = Math.min(1, p.t / PULL),
      pull = Math.pow(done, 1.4);
    orbiting(p.radius * (1 - pull * 0.92), p.angle + pull * Math.PI * 2 * p.turns, 0.24 + (1 - done) * 0.12, p.glyph, 0.99);
    if (done === 1 && wave < 0) wave = core;
  }
  pieces = pieces.filter((p) => p.t < PULL);
  if (wave >= 0) {
    wave += 90 * dt;
    if (wave > reach) wave = -1;
  }

  buckets.forEach((list, level) => {
    ctx.globalAlpha = LEVELS[level];
    for (const [glyph, x, y] of list) ctx.fillText(glyph, x, y);
  });
}

function loop(now: number) {
  frame = requestAnimationFrame(loop);
  const elapsed = now - last;
  if (elapsed < FRAME) return;
  last = now;
  // « Réduire les animations » : une image fixe, redessinée pour suivre la taille et le thème.
  const dt = still.matches ? 0 : Math.min(0.1, elapsed / 1000);
  time += dt * SPEED;
  draw(dt);
}
onMounted(() => (frame = requestAnimationFrame(loop)));
onBeforeUnmount(() => cancelAnimationFrame(frame));
</script>
<template>
  <canvas ref="canvas" class="horizon" aria-hidden="true"></canvas>
</template>
<style scoped>
/* Les bords s'estompent, et la zone du texte court, à gauche, reste pâle. */
.horizon{position:absolute;inset:0;width:100%;height:100%;pointer-events:none;border-radius:inherit;color:light-dark(#1a1a1e,#ededef);opacity:.72;mask-image:linear-gradient(90deg,transparent 0,#0003 24%,#000 37%,#000 67%,#0007 82%,transparent 100%)}
/* Sur fond clair, les caractères fins paraissent plus pâles. */
:global(:root[data-theme="light"] .horizon){opacity:.95}
</style>
