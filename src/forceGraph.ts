// Calculs de la grande carte du graphe, sans dessin : taille des points, noms affichés, cadrage, point visé.
// Ils restent purs pour être testés sous Node (tools/forceGraph.test.mjs).

export type Placed = { id: string; x: number; y: number; r: number; rank: number };
export type View = { k: number; x: number; y: number };

/** Rayon d'un point : les nœuds importants sont plus gros, sans écraser les autres. */
export function radiusOf(kind: string, rank = 0, degree = 0) {
  if (kind === "DOC") return 3.5;
  const weight = Math.max(rank, Math.min(1, degree / 25));
  return 4.5 + 9 * Math.sqrt(Math.max(0, Math.min(1, weight)));
}

/** Les nœuds dont le nom s'affiche : tous de près, les plus importants de loin.
 *  Le point choisi, ses voisins et le point survolé gardent toujours leur nom. */
export function labelled(points: Placed[], k: number, always: Set<string> = new Set(), limit = 1500) {
  const shown = new Set(always);
  if (k >= 1.6) {
    for (const p of points.slice(0, limit)) shown.add(p.id);
    return shown;
  }
  // De loin, environ 18 noms à l'échelle 0,3 et beaucoup plus en s'approchant.
  const budget = Math.round(18 * Math.pow(Math.max(k, 0.05) / 0.3, 2));
  // Comparaison simple : ce tri tourne à chaque image, localeCompare y coûterait des dizaines de millisecondes.
  const order = [...points].sort((a, b) => b.rank - a.rank || b.r - a.r || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  for (const p of order.slice(0, budget)) shown.add(p.id);
  return shown;
}

/** Le cadrage qui montre tous les points dans une zone de `w` × `h` pixels. */
export function fitView(points: { x: number; y: number; r?: number }[], w: number, h: number, pad = 40, max = 2): View {
  if (!points.length || w <= 0 || h <= 0) return { k: 1, x: w / 2, y: h / 2 };
  let [l, r, t, b] = [Infinity, -Infinity, Infinity, -Infinity];
  for (const p of points) {
    const s = p.r ?? 0;
    l = Math.min(l, p.x - s);
    r = Math.max(r, p.x + s);
    t = Math.min(t, p.y - s);
    b = Math.max(b, p.y + s + 14);
  }
  const k = Math.min(max, (w - 2 * pad) / Math.max(r - l, 1), (h - 2 * pad) / Math.max(b - t, 1));
  return { k, x: w / 2 - ((l + r) / 2) * k, y: h / 2 - ((t + b) / 2) * k };
}

/** Coordonnées écran vers coordonnées du dessin. */
export const toWorld = (v: View, sx: number, sy: number) => ({ x: (sx - v.x) / v.k, y: (sy - v.y) / v.k });

/** Zoom autour d'un point de l'écran : ce point ne bouge pas. */
export function zoomAt(v: View, sx: number, sy: number, factor: number, min = 0.05, max = 6): View {
  const k = Math.min(max, Math.max(min, v.k * factor));
  const w = toWorld(v, sx, sy);
  return { k, x: sx - w.x * k, y: sy - w.y * k };
}

/** Le point sous le curseur, avec une marge pour les petits points ; le plus proche l'emporte. */
export function hit<P extends Placed>(points: P[], v: View, sx: number, sy: number, slop = 5): P | undefined {
  const at = toWorld(v, sx, sy);
  let best: P | undefined;
  let bestDistance = Infinity;
  for (const p of points) {
    const d = Math.hypot(p.x - at.x, p.y - at.y);
    if (d <= p.r + slop / v.k && d < bestDistance) {
      best = p;
      bestDistance = d;
    }
  }
  return best;
}

/** Le cadrage qui amène un point au centre, sans changer l'échelle (sauf si elle est trop petite pour le lire). */
export function centerOn(v: View, p: { x: number; y: number }, w: number, h: number, minK = 0.8): View {
  const k = Math.max(v.k, minK);
  return { k, x: w / 2 - p.x * k, y: h / 2 - p.y * k };
}

/** Interpolation entre deux cadrages, pour un déplacement de caméra doux. */
export function between(a: View, b: View, t: number): View {
  const e = t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
  // L'échelle se mélange en logarithme : le zoom paraît régulier.
  const k = Math.exp(Math.log(a.k) + (Math.log(b.k) - Math.log(a.k)) * e);
  return { k, x: a.x + (b.x - a.x) * e, y: a.y + (b.y - a.y) * e };
}

/** Voisins directs de chaque point. */
export function neighbourhood(edges: { source: string; target: string }[]) {
  const near = new Map<string, Set<string>>();
  for (const e of edges) {
    if (!near.has(e.source)) near.set(e.source, new Set());
    if (!near.has(e.target)) near.set(e.target, new Set());
    near.get(e.source)!.add(e.target);
    near.get(e.target)!.add(e.source);
  }
  return near;
}

/** Comptes par type, pour la légende qui sert aussi de filtre. */
export function countKinds(nodes: { kind: string }[]) {
  const counts = new Map<string, number>();
  for (const n of nodes) counts.set(n.kind, (counts.get(n.kind) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1]);
}

/** Les pointillés coûtent cher à dessiner : au-delà de ce nombre de liens visibles, ils deviennent des traits fins. */
export const DASH_LIMIT = 400;

export type Box = { id: string; x: number; y: number; w: number; h: number };
/** Garde les étiquettes qui ne se chevauchent pas, dans l'ordre donné (les plus importantes d'abord).
 *  Coordonnées à l'écran ; une grille évite de comparer chaque étiquette à toutes les autres. */
export function declutter(boxes: Box[], cell = 80) {
  const grid = new Map<string, Box[]>();
  const kept = new Set<string>();
  for (const b of boxes) {
    const [x0, x1, y0, y1] = [Math.floor(b.x / cell), Math.floor((b.x + b.w) / cell), Math.floor(b.y / cell), Math.floor((b.y + b.h) / cell)];
    let clash = false;
    for (let gx = x0; gx <= x1 && !clash; gx++)
      for (let gy = y0; gy <= y1 && !clash; gy++)
        for (const o of grid.get(gx + ":" + gy) ?? [])
          if (b.x < o.x + o.w && o.x < b.x + b.w && b.y < o.y + o.h && o.y < b.y + b.h) {
            clash = true;
            break;
          }
    if (clash) continue;
    kept.add(b.id);
    for (let gx = x0; gx <= x1; gx++)
      for (let gy = y0; gy <= y1; gy++) {
        const key = gx + ":" + gy;
        if (!grid.has(key)) grid.set(key, []);
        grid.get(key)!.push(b);
      }
  }
  return kept;
}
