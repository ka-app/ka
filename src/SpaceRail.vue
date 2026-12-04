<script setup lang="ts">
// La barre latérale, d'après celle de Fluid Functionalism : repliée au repos, elle s'élargit au survol
// par-dessus la page et montre les noms et l'arbre des dossiers. On peut la garder ouverte.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ChevronRight, Layers3, Lock, Moon, Palette, PanelLeftClose, PanelLeftOpen, Pencil, Plus, Settings, Sun, Trash2, Volume2, VolumeX, Waypoints } from "@lucide/vue";
import { ContextMenuRoot, ContextMenuTrigger, ContextMenuPortal, ContextMenuContent, ContextMenuItem } from "reka-ui";
import { light, toggleTheme } from "./theme";
import { kokoroReady, voiceMuted, toggleVoiceMute } from "./speech";
import { spaceColor, type Space } from "./api";
import AppearancePicker from "./AppearancePicker.vue";
import FluidScroll from "./FluidScroll.vue";
import SpaceMark from "./SpaceMark.vue";
import { t } from "./i18n";

export type Counts = Record<string, { items: number; pending: number }>;
const props = defineProps<{
  spaces: Space[];
  scope: string;
  counts: Counts;
  today: boolean;
  graph: boolean;
  settings: boolean;
}>();
const emit = defineEmits<{
  manage: [space: Space, action: "rename" | "color" | "delete"];
  today: [];
  select: [string];
  create: [name: string, isolated: boolean, parent: string, color: string, icon: string];
  links: [];
  settings: [];
  pinned: [boolean];
}>();

// De simples préférences d'affichage : sans stockage, la barre reste utilisable.
function recall<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "") as T;
  } catch {
    return fallback;
  }
}
function keep(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* préférence perdue, rien d'autre */
  }
}

const pending = (id: string) => props.counts[id]?.pending ?? 0;
function detail(s: Space) {
  const c = props.counts[s.id];
  const parts = c ? [t("names.items", { n: c.items }), ...(c.pending ? [t("rail.pending", { n: c.pending })] : [])] : [];
  return [s.path, ...parts, ...(s.isolated ? [t("rail.isolated")] : [])].join(" · ");
}

const byId = computed(() => new Map(props.spaces.map((s) => [s.id, s])));
const childrenOf = computed(() => {
  const map = new Map<string, Space[]>();
  for (const s of props.spaces) map.set(s.parent ?? "", [...(map.get(s.parent ?? "") ?? []), s]);
  return map;
});
/** Les dossiers dans l'ordre de l'arbre, avec leur rang parmi leurs frères pour l'arrivée en cascade. */
const tree = computed(() => {
  const walk = (parent: string): { space: Space; rank: number }[] =>
    (childrenOf.value.get(parent) ?? []).flatMap((space, rank) => [{ space, rank }, ...walk(space.id)]);
  return walk("");
});
const opened = ref(new Set<string>(recall<string[]>("coffre.rail.open", [])));
const families = computed(() =>
  (childrenOf.value.get("") ?? []).map((root) => {
    const from = tree.value.findIndex((t) => t.space.id === root.id),
      next = tree.value.findIndex((t, i) => i > from && !t.space.parent);
    const members = tree.value.slice(from, next < 0 ? undefined : next);
    return { id: root.id, members, grouped: members.length > 1 && opened.value.has(root.id) };
  }),
);
const ancestors = (s: Space) => {
  const out: string[] = [];
  for (let p = s.parent; p && !out.includes(p); p = byId.value.get(p)?.parent ?? null) out.push(p);
  return out;
};
const shown = (s: Space) => ancestors(s).every((id) => opened.value.has(id));
function setOpen(id: string, value: boolean) {
  const next = new Set(opened.value);
  if (value) next.add(id);
  else next.delete(id);
  opened.value = next;
  keep("coffre.rail.open", [...next]);
}
// L'espace où l'on est reste toujours visible dans l'arbre.
watch(
  () => [props.scope, props.spaces] as const,
  () => {
    const current = byId.value.get(props.scope);
    if (current) for (const id of ancestors(current)) if (!opened.value.has(id)) setOpen(id, true);
  },
  { immediate: true },
);
function choose(s: Space) {
  const parent = childrenOf.value.has(s.id);
  // Un clic ouvre le dossier ; un second clic sur le dossier choisi le referme.
  if (parent) setOpen(s.id, props.scope === s.id ? !opened.value.has(s.id) : true);
  emit("select", s.id);
}

const wide = matchMedia("(min-width: 1400px)");
const roomy = ref(wide.matches),
  wanted = ref(recall("coffre.rail.pinned", false)),
  pinned = computed(() => wanted.value && roomy.value),
  hovering = ref(false),
  focused = ref(false),
  menu = ref(false);
const resize = () => (roomy.value = wide.matches);
watch(pinned, (value) => emit("pinned", value), { immediate: true });
function togglePin() {
  wanted.value = !pinned.value;
  keep("coffre.rail.pinned", wanted.value);
  if (!wanted.value) hovering.value = false;
}
let timer: ReturnType<typeof setTimeout> | undefined;
// Un court délai : traverser la barre ne l'ouvre pas, et en sortir d'un pixel ne la referme pas.
function hover(value: boolean) {
  clearTimeout(timer);
  timer = setTimeout(() => (hovering.value = value), value ? 110 : 220);
}
const focusIn = (e: FocusEvent) => (focused.value = (e.target as HTMLElement).matches(":focus-visible"));
function focusOut(e: FocusEvent) {
  if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) focused.value = false;
}

const adding = ref(false),
  name = ref(""),
  isolated = ref(false),
  nested = ref(false),
  color = ref(""),
  icon = ref(""),
  field = ref<HTMLInputElement>(),
  plus = ref<HTMLButtonElement>();
const expanded = computed(() => pinned.value || hovering.value || focused.value || menu.value || adding.value);
// La couleur proposée suit l'ordre de création, comme celle que l'espace aura sans choix.
const nextColor = computed(() => spaceColor({ color: null, order: Math.max(0, ...props.spaces.map((s) => s.order)) + 1 } as Space));
async function toggleAdd() {
  if (adding.value) return close();
  adding.value = true;
  name.value = color.value = icon.value = "";
  isolated.value = nested.value = false;
  await nextTick();
  field.value?.focus();
}
function close(refocus = false) {
  adding.value = false;
  if (refocus) plus.value?.focus();
}
function submit() {
  emit("create", name.value, isolated.value, nested.value ? props.scope : "", color.value, icon.value);
  close();
}
function outside(e: PointerEvent) {
  if (adding.value && !(e.target as Element).closest(".rail-add, .rail-plus")) close();
}
onMounted(() => {
  window.addEventListener("pointerdown", outside, true);
  wide.addEventListener("change", resize);
});
onBeforeUnmount(() => {
  clearTimeout(timer);
  window.removeEventListener("pointerdown", outside, true);
  wide.removeEventListener("change", resize);
});
</script>
<template>
  <div class="rail-zone">
    <nav
      class="rail"
      :class="{ expanded, pinned }"
      :aria-label="t('rail.spaces')"
      @pointerenter="hover(true)"
      @pointerleave="hover(false)"
      @focusin="focusIn"
      @focusout="focusOut"
    >
      <div class="head">
        <button
          class="rail-pin"
          :disabled="!roomy"
          :aria-pressed="pinned"
          :aria-label="pinned ? t('rail.collapse') : t('rail.keepOpen')"
          :title="!roomy ? t('rail.opensOnHover') : pinned ? t('rail.collapse') : t('rail.keepOpen')"
          @click="togglePin"
        >
          <PanelLeftClose v-if="pinned" :size="17" aria-hidden="true" /><PanelLeftOpen v-else :size="17" aria-hidden="true" />
        </button>
        <span class="label brand-label">{{ t("rail.mySpaces") }}</span>
      </div>
      <FluidScroll class="rail-spaces">
        <div v-fluid="{ items: '.rail-today, .fold.shown .item', selected: '.item[aria-current=page]', nearest: true }" class="tree">
          <button class="item rail-today" :aria-label="t('app.wholeVault')" :aria-current="today ? 'page' : undefined" @click="emit('today')">
            <span class="tile"><Layers3 :size="18" aria-hidden="true" /></span><span class="label">{{ t("app.wholeVault") }}</span>
            <span class="label count">{{ counts[""]?.items ?? "" }}</span>
          </button>
          <!-- Un dossier et ses sous-dossiers : ouvert et replié, ils forment un seul bloc. -->
          <div v-for="family in families" :key="family.id" class="family" :class="{ grouped: family.grouped }">
            <div
              v-for="{ space: s, rank } in family.members"
              :key="s.id"
              class="fold"
              :class="{ shown: shown(s) }"
              :inert="!shown(s)"
              :style="{ '--depth': Math.min(s.depth, 4), '--delay': Math.min(rank, 5) * 28 + 'ms' }"
            >
              <div class="fold-body">
                <div class="line" :class="{ child: s.depth }">
                  <ContextMenuRoot @update:open="menu = $event">
                    <ContextMenuTrigger as-child>
                      <button
                        class="item pill"
                        :class="{ kid: s.depth }"
                        :aria-label="s.path + (s.isolated ? t('rail.isolatedSuffix') : '')"
                        :aria-description="detail(s)"
                        :aria-current="scope === s.id ? 'page' : undefined"
                        @click="choose(s)"
                      >
                        <span class="tile">
                          <SpaceMark :name="s.name" :color="spaceColor(s)" :icon="s.icon" />
                          <b v-if="pending(s.id)" class="badge" aria-hidden="true">{{ pending(s.id) > 99 ? "99+" : pending(s.id) }}</b>
                          <i v-if="childrenOf.has(s.id) && !opened.has(s.id)" class="more" :style="{ '--c': spaceColor(s) }" aria-hidden="true"></i>
                        </span>
                        <span class="label name">{{ s.name }}</span>
                        <Lock v-if="s.isolated" :size="12" class="label lock" aria-hidden="true" />
                        <span class="label count">{{ counts[s.id]?.items ?? "" }}</span>
                      </button>
                    </ContextMenuTrigger>
                    <ContextMenuPortal>
                      <ContextMenuContent class="deposit-menu space-actions" :collision-padding="8">
                        <ContextMenuItem @select="emit('manage', s, 'rename')"><Pencil aria-hidden="true" />{{ t("common.rename") }}</ContextMenuItem>
                        <ContextMenuItem @select="emit('manage', s, 'color')"><Palette aria-hidden="true" />{{ t("app.iconColor") }}</ContextMenuItem>
                        <ContextMenuItem @select="emit('manage', s, 'delete')"><Trash2 aria-hidden="true" />{{ t("common.deleteEllipsis") }}</ContextMenuItem>
                      </ContextMenuContent>
                    </ContextMenuPortal>
                  </ContextMenuRoot>
                  <button
                    v-if="childrenOf.has(s.id)"
                    class="chevron"
                    :aria-expanded="opened.has(s.id)"
                    :aria-label="opened.has(s.id) ? t('rail.foldName', { name: s.name }) : t('rail.unfoldName', { name: s.name })"
                    :tabindex="expanded ? 0 : -1"
                    @click="setOpen(s.id, !opened.has(s.id))"
                  >
                    <ChevronRight :size="14" aria-hidden="true" />
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </FluidScroll>
      <div v-fluid="{ items: '.item', selected: '.item[aria-current=page]', nearest: true }" class="foot">
        <button ref="plus" class="item rail-plus" :aria-label="t('rail.newSpace')" :aria-expanded="adding" @click="toggleAdd">
          <span class="tile dashed"><Plus :size="17" aria-hidden="true" /></span><span class="label">{{ t("rail.newSpace") }}</span>
        </button>
        <button class="item rail-tool" :aria-label="t('rail.links')" :aria-current="graph ? 'page' : undefined" @click="emit('links')">
          <span class="tile"><Waypoints :size="17" aria-hidden="true" /></span><span class="label">{{ t("rail.links") }}</span>
        </button>
        <button class="item rail-tool gear-button" :aria-label="t('settings.title')" :class="{ open: settings }" @click="emit('settings')">
          <span class="tile"><Settings :size="17" aria-hidden="true" /></span><span class="label">{{ t("settings.title") }}</span>
        </button>
        <button
          v-if="kokoroReady"
          class="item rail-tool voice-toggle"
          :aria-label="voiceMuted ? t('rail.unmuteVoice') : t('rail.muteVoice')"
          :aria-pressed="voiceMuted"
          @click="toggleVoiceMute"
        >
          <span class="tile"><VolumeX v-if="voiceMuted" :size="17" aria-hidden="true" /><Volume2 v-else :size="17" aria-hidden="true" /></span>
          <span class="label">{{ voiceMuted ? t("rail.unmuteVoice") : t("rail.muteVoice") }}</span>
        </button>
        <button class="item rail-tool" :aria-label="light ? t('rail.darkMode') : t('rail.lightMode')" @click="toggleTheme">
          <span class="tile"><Moon v-if="light" :size="17" aria-hidden="true" /><Sun v-else :size="17" aria-hidden="true" /></span><span class="label">{{ light ? t("rail.darkMode") : t("rail.lightMode") }}</span>
        </button>
      </div>
      <form v-if="adding" class="rail-add" :aria-label="t('rail.createSpace')" @submit.prevent="submit" @keydown.esc.stop.prevent="close(true)">
        <label>{{ t("rail.name") }}<input ref="field" v-model="name" required maxlength="100" :placeholder="t('rail.namePlaceholder')" /></label>
        <AppearancePicker :name="name" :color="color || nextColor" :custom="!!color" :icon="icon" @color="color = $event" @icon="icon = $event" />
        <label v-if="scope" class="isolate-choice"><input v-model="nested" type="checkbox" /> {{ t("rail.subfolderOf", { name: byId.get(scope)?.name ?? "" }) }}</label>
        <label class="isolate-choice"><input v-model="isolated" type="checkbox" /> {{ t("app.isolate") }}</label>
        <p v-if="isolated" class="isolate-help">{{ t("rail.isolateHelp") }}</p>
        <button class="control">{{ t("rail.create") }}</button>
      </form>
    </nav>
  </div>
</template>
<style scoped>
/* La barre est toujours là, avec le même fond que les cases de l'application : en s'élargissant, elle ne surgit pas de nulle part. */
.rail-zone{position:fixed;z-index:4;left:8px;top:68px;bottom:8px;pointer-events:none}
.rail{--closed:64px;--open:256px;pointer-events:auto;display:flex;flex-direction:column;width:var(--closed);height:100%;padding:8px;
  border:1px solid var(--border);border-radius:18px;background:var(--surface-2);
  transition:width var(--spring-slow),box-shadow var(--spring-moderate)}
.rail.expanded{width:var(--open)}
.rail.expanded:not(.pinned){box-shadow:var(--shadow-5)}
.rail button:not(.control){position:relative}
.head{display:flex;gap:8px;align-items:center;flex:none;height:40px;margin-bottom:6px;padding:0 3px 8px;border-bottom:1px solid var(--hairline);overflow:hidden}
.rail-pin{flex:none;display:grid;place-items:center;width:40px;height:30px;border-radius:9px;color:var(--muted)}
.rail-pin:hover:not(:disabled){background:var(--hover);color:var(--fg)}
.rail-pin:disabled{cursor:default}
.rail-pin[aria-pressed=true]{background:var(--active);color:var(--fg)}
.brand-label{font-size:12px;color:var(--muted)}
.rail-spaces{flex:1;min-height:60px}
.tree{display:flex;flex-direction:column;gap:6px;padding:2px 0}
.family{display:flex;flex-direction:column;border-radius:15px;transition:background-color var(--spring-moderate)}
/* Replié, un dossier ouvert et ses sous-dossiers tiennent dans un même bloc : plus de trait ni de repère à côté. */
.rail:not(.expanded) .family.grouped{background:var(--hover)}
/* Un peu d'air entre deux lignes d'une même famille, sans en laisser aux dossiers repliés. */
.fold-body .line{padding-block:1px}
.fold:not(:first-child) .fold-body .line{padding-top:3px}
.item :deep(.space-mark){transition:scale var(--spring-moderate),box-shadow var(--spring-moderate)}
.item:hover :deep(.space-mark),.item.is-lit :deep(.space-mark){scale:1.08}
.item:active :deep(.space-mark){scale:.96}
.item[aria-current=page] :deep(.space-mark){box-shadow:0 0 0 1.5px color-mix(in srgb,var(--c) 75%,transparent)}
.item .label.name{transition:opacity var(--exit-fast),translate var(--spring-moderate)}
.item.is-lit .label.name{translate:2px 0}
.item{display:flex;gap:10px;align-items:center;flex:1;width:100%;min-width:0;height:46px;padding:0 3px;border-radius:12px;text-align:left;overflow:hidden}
.item:focus-visible{outline:1px solid var(--fg-muted);outline-offset:-2px;border-radius:12px}
.tile{position:relative;flex:none;display:grid;place-items:center;width:40px;height:40px;border-radius:12px;color:var(--fg-muted);transition:width var(--spring-moderate),height var(--spring-moderate)}
.item:hover .tile{color:var(--fg)}
.dashed{border:1px dashed var(--border)}
.label{opacity:0;white-space:nowrap;transition:opacity var(--exit-fast)}
.expanded .label{opacity:1;transition:opacity var(--spring-moderate) 60ms}
.name,.item>.label:not(.count):not(.lock){flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;font-size:13.5px}
.lock{flex:none;color:var(--muted)}
.count{flex:none;min-width:20px;margin-right:7px;font-size:11.5px;color:var(--muted);text-align:right;font-variant-numeric:tabular-nums}
.line{display:flex;align-items:center;min-width:0}
.line:has(.chevron) .item{padding-right:30px}
.line:has(.chevron) .count{margin-right:0}
.chevron{position:absolute;right:4px;display:grid;place-items:center;width:24px;height:24px;border-radius:7px;color:var(--muted);opacity:0;pointer-events:none;transition:opacity var(--exit-fast)}
.chevron svg{transition:rotate var(--spring-moderate)}
.chevron[aria-expanded=true] svg{rotate:90deg}
.chevron:hover{background:var(--active);color:var(--fg)}
.expanded .chevron{opacity:1;pointer-events:auto}
/* .line porte la flèche, posée par-dessus la ligne. */
.rail .line{position:relative}
.rail .line>.chevron{position:absolute;z-index:2;top:50%;translate:0 -50%}
/* Les sous-dossiers se déplient en hauteur, avec un ressort, et arrivent l'un après l'autre. */
.fold{display:grid;grid-template-rows:0fr;opacity:0;transition:grid-template-rows var(--spring-slow),opacity var(--exit-fast)}
.fold.shown{grid-template-rows:1fr;opacity:1;transition:grid-template-rows var(--spring-slow) var(--delay),opacity var(--spring-moderate) var(--delay)}
.fold-body{min-height:0;overflow:hidden;visibility:hidden;transition:visibility 0s 240ms}
.fold.shown>.fold-body{visibility:visible;transition:none}
.item.kid{height:40px}
.kid .tile{width:40px;height:32px}
.kid .tile :deep(.space-mark){--mark:28px}
/* Ouverte : le retrait et un trait par niveau. */
.line.child::before{content:"";position:absolute;left:3px;top:0;bottom:0;width:2px;opacity:0;transition:opacity var(--exit-fast)}
.line.child{padding-left:0;transition:padding-left var(--spring-slow)}
.expanded .line.child{padding-left:calc(var(--depth) * 18px)}
.expanded .line.child::before{opacity:1;left:20px;width:calc((var(--depth) - 1) * 18px + 1px);
  background:repeating-linear-gradient(90deg,var(--border) 0 1px,transparent 1px 18px)}
.badge{position:absolute;top:-1px;right:-2px;z-index:1;min-width:16px;height:16px;padding:0 4px;border-radius:8px;background:var(--warm);color:var(--on-warm);font-size:10px;line-height:16px;text-align:center;box-shadow:0 0 0 2px var(--surface-2)}
/* Dossier refermé : le bord d'une seconde pastille dépasse dessous. */
.more{position:absolute;left:50%;bottom:-1px;width:22px;height:3px;translate:-50% 0;border-radius:0 0 7px 7px;opacity:.7;background:light-dark(oklch(from var(--c) min(l,.6) c h),var(--c))}
.expanded .more{opacity:0}
.foot{flex:none;display:flex;flex-direction:column;gap:3px;margin-top:6px;padding-top:6px;border-top:1px solid var(--hairline)}
.foot .item{flex:none;height:40px}
.foot .tile{height:36px}
.gear-button.open{background:var(--active)}
.rail-add{position:fixed;left:calc(8px + 256px + 8px);bottom:16px;z-index:9;width:min(312px,calc(100vw - 296px));max-height:calc(100vh - 92px);overflow:auto;display:grid;gap:11px;font-size:13px}
.rail-add input:not([type="checkbox"]):not([type="color"]){display:block;width:100%;margin-top:4px;color:inherit;padding:8px 10px}
.isolate-choice{display:flex;gap:.5rem;align-items:center}
.isolate-help{margin:0;font-size:.8rem;color:var(--muted)}
@media (prefers-reduced-motion:reduce){.rail,.fold,.fold.shown,.line.child,.tile,.chevron svg,.label,.expanded .label{transition:none}}
</style>
