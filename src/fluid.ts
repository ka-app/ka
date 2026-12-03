// Fluid Functionalism (MIT, © Micka Touillaud) transposé en Vue : la bibliothèque d'origine est en React.
// Ici : le survol fluide (un seul voile qui glisse d'un élément à l'autre), la pastille de l'onglet choisi
// et l'infobulle partagée. Les vitesses, surfaces et barres de défilement sont dans fluid.css.
import type { Directive } from "vue";

type Options = {
  /** Les éléments qui s'allument. */
  items: string;
  /** Celui qui est choisi : il porte sa propre pastille, qui glisse quand le choix change. */
  selected?: string;
  /** Éclairer l'élément le plus proche quand le pointeur est entre deux. */
  nearest?: boolean;
};

type State = { stop: () => void; sync: () => void };
const states = new WeakMap<HTMLElement, State>();
const still = () => matchMedia("(hover: none)").matches;

/** La place d'un élément dans son conteneur, sans tenir compte des zooms d'entrée. */
function box(container: HTMLElement, item: HTMLElement) {
  let x = 0,
    y = 0,
    node: HTMLElement | null = item;
  while (node && node !== container) {
    x += node.offsetLeft;
    y += node.offsetTop;
    node = node.offsetParent as HTMLElement | null;
    if (node && !container.contains(node) && node !== container) {
      const a = item.getBoundingClientRect(),
        b = container.getBoundingClientRect();
      return { x: a.left - b.left + container.scrollLeft, y: a.top - b.top + container.scrollTop, w: a.width, h: a.height };
    }
  }
  return { x, y, w: item.offsetWidth, h: item.offsetHeight };
}

function place(layer: HTMLElement, container: HTMLElement, item: HTMLElement) {
  const b = box(container, item);
  layer.style.transform = `translate(${b.x}px, ${b.y}px)`;
  layer.style.width = b.w + "px";
  layer.style.height = b.h + "px";
  layer.style.borderRadius = getComputedStyle(item).borderRadius;
}

function mount(el: HTMLElement, options: Options): State {
  el.classList.add("fluid");
  if (getComputedStyle(el).position === "static") el.style.position = "relative";
  const layer = (kind: string) => {
    const span = document.createElement("span");
    span.className = kind;
    span.setAttribute("aria-hidden", "true");
    el.appendChild(span);
    return span;
  };
  const hover = layer("fluid-hover"),
    chosen = options.selected ? layer("fluid-chosen") : undefined;
  let lit: HTMLElement | undefined;
  const list = () => Array.from(el.querySelectorAll<HTMLElement>(options.items));

  function light(item: HTMLElement | undefined) {
    if (item === lit) return;
    lit?.classList.remove("is-lit");
    if (!item || (options.selected && item.matches(options.selected)) || item.matches(":disabled")) {
      lit = undefined;
      hover.classList.remove("on");
      return;
    }
    // Une entrée dans la liste apparaît sur place ; d'un élément au suivant, le voile glisse.
    const fresh = !hover.classList.contains("on");
    hover.classList.toggle("jump", fresh);
    place(hover, el, item);
    if (fresh) void hover.offsetWidth;
    hover.classList.remove("jump");
    hover.classList.add("on");
    item.classList.add("is-lit");
    lit = item;
  }
  function move(event: PointerEvent) {
    if (event.pointerType === "touch" || still()) return;
    const inside = (event.target as HTMLElement).closest<HTMLElement>(options.items);
    if (inside && el.contains(inside)) return light(inside);
    if (!options.nearest) return light(undefined);
    let best: HTMLElement | undefined,
      distance = Infinity;
    for (const item of list()) {
      const r = item.getBoundingClientRect();
      const d = Math.hypot(event.clientX - (r.left + r.width / 2), event.clientY - (r.top + r.height / 2));
      if (d < distance) [best, distance] = [item, d];
    }
    light(best);
  }
  const leave = () => light(undefined);
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerleave", leave);

  let frame = 0,
    placed = false;
  function sync() {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      if (lit && !lit.isConnected) light(undefined);
      else if (lit) place(hover, el, lit);
      if (!chosen) return;
      const item = el.querySelector<HTMLElement>(options.selected!);
      chosen.classList.toggle("on", !!item);
      if (!item) return;
      chosen.classList.toggle("jump", !placed);
      place(chosen, el, item);
      placed = true;
    });
  }
  // Les listes changent (ajout, tri, choix) : on replace les voiles sans toucher au contenu.
  const watcher = new MutationObserver((records) => {
    if (records.some((r) => r.target !== hover && r.target !== chosen)) sync();
  });
  watcher.observe(el, { subtree: true, childList: true, attributes: true, attributeFilter: ["class", "aria-pressed", "aria-selected", "aria-current", "data-selected", "open"] });
  const size = new ResizeObserver(sync);
  size.observe(el);
  sync();
  return {
    sync,
    stop() {
      cancelAnimationFrame(frame);
      watcher.disconnect();
      size.disconnect();
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerleave", leave);
      hover.remove();
      chosen?.remove();
    },
  };
}

export const vFluid: Directive<HTMLElement, Options> = {
  mounted(el, binding) {
    if (el.nodeType === 1) states.set(el, mount(el, binding.value));
  },
  updated(el) {
    states.get(el)?.sync();
  },
  unmounted(el) {
    states.get(el)?.stop();
    states.delete(el);
  },
};

/** Une seule infobulle pour toute l'application : d'un bouton à son voisin, elle glisse au lieu de clignoter.
 *  Elle reprend le `title` des boutons, à la place de l'infobulle de Windows. */
export function tooltips() {
  const bubble = document.createElement("div");
  bubble.className = "fluid-tip";
  // Le nom est déjà porté par aria-label : la bulle ne sert qu’à l’œil.
  bubble.setAttribute("aria-hidden", "true");
  document.body.appendChild(bubble);
  let owner: HTMLElement | undefined,
    timer: ReturnType<typeof setTimeout> | undefined,
    closedAt = 0;
  function hide() {
    clearTimeout(timer);
    if (bubble.classList.contains("on")) closedAt = performance.now();
    bubble.classList.remove("on");
    owner = undefined;
  }
  function show(target: HTMLElement) {
    const text = target.dataset.tip;
    if (!text || !target.isConnected) return hide();
    const warm = bubble.classList.contains("on") || performance.now() - closedAt < 300;
    bubble.classList.toggle("jump", !bubble.classList.contains("on"));
    bubble.textContent = text;
    const r = target.getBoundingClientRect(),
      w = bubble.offsetWidth,
      h = bubble.offsetHeight;
    const x = Math.min(innerWidth - w - 8, Math.max(8, r.left + r.width / 2 - w / 2));
    const above = r.top - h - 8;
    bubble.style.translate = `${Math.round(x)}px ${Math.round(above < 8 ? r.bottom + 8 : above)}px`;
    if (warm) bubble.classList.remove("jump");
    bubble.classList.add("on");
  }
  function over(event: Event) {
    const target = (event.target as HTMLElement).closest?.<HTMLElement>("button[title], label[title], [data-tip]");
    if (!target) return hide();
    const title = target.getAttribute("title");
    if (title) {
      target.dataset.tip = title;
      // Le nom lu par un lecteur d'écran ne doit pas disparaître avec le `title`.
      if (!target.hasAttribute("aria-label") && !target.textContent?.trim()) target.setAttribute("aria-label", title);
      target.removeAttribute("title");
    }
    if (target === owner) return;
    owner = target;
    clearTimeout(timer);
    const warm = bubble.classList.contains("on") || performance.now() - closedAt < 300;
    timer = setTimeout(() => show(target), warm ? 0 : 200);
  }
  document.addEventListener("pointerover", over);
  document.addEventListener("focusin", (e) => (e.target as HTMLElement).matches?.(":focus-visible") && over(e));
  for (const event of ["pointerdown", "keydown", "wheel", "focusout"]) document.addEventListener(event, hide, { passive: true });
}
