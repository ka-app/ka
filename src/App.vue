<script setup lang="ts">
import EntryOrb from "./EntryOrb.vue";
import VaultSlider, { type SliderState } from "./VaultSlider.vue";
import {
  computed,
  watch,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
} from "vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  call,
  day,
  clock,
  type Answer, type Assist, type Visual, type VisualKind,
  type Doc,
  type Entity,
  type Hit,
  type Space,
  type Item,
  spaceColor,
} from "./api";
import VoiceActivity from "./VoiceActivity.vue";
import HorizonField from "./HorizonField.vue";
import DepositRow from "./DepositRow.vue";
import MagicText from "./MagicText.vue";
import { ArrowLeft, Mic, Square, Paperclip, FolderOpen, Lock, LayoutDashboard, ListChecks, Pencil, Trash2, FileText, ListTodo, NotebookPen, Lightbulb, Table2, GanttChart, ChartColumn, Languages, KeyRound, ArchiveRestore, LifeBuoy, Volume2, VolumeX } from "@lucide/vue";
import Overview from "./Overview.vue";
import ReviewView from "./ReviewView.vue";
import AssistView from "./AssistView.vue";
import VisualView from "./VisualView.vue";
import Feedback from "./Feedback.vue";
import NameFixes from "./NameFixes.vue";
import HomeTasks from "./HomeTasks.vue";
import HomeGraph from "./HomeGraph.vue";
import HomeNotes from "./HomeNotes.vue";
import ThinkingIndicator from "./ThinkingIndicator.vue";
import SourceView from "./SourceView.vue";
import Settings from "./Settings.vue";
import Startup from "./Startup.vue";
import TitleBar from "./TitleBar.vue";
import SpaceRail, { type Counts } from "./SpaceRail.vue";
import AppearancePicker from "./AppearancePicker.vue";
import SpaceMark from "./SpaceMark.vue";
import SpacePicker from "./SpacePicker.vue";
import GraphView from "./GraphView.vue";
import Onboarding from "./Onboarding.vue";
import { looksLikeQuestion, assistKind, visualKind, type AssistKind } from "./intent";
import { t, num, errorText, serverText, locale, locales, setLocale } from "./i18n";
import { entityLabel } from "./entityText";
import {
  kokoroReady,
  speaking,
  synthesizing,
  voiceMuted,
  refreshKokoroReady,
  speakText,
  stopSpeaking,
  toggleVoiceMute,
} from "./speech";
type Opened = { session: string; path: string; phrase?: string; items: Item[] };
// L'IA rédige dans la langue de l'interface : le cœur la connaît dès le lancement et à chaque changement.
watch(locale, (code) => void call("locale_set", { locale: code }).catch(() => undefined), { immediate: true });
const remembered = ref(false);
const slider = ref<InstanceType<typeof VaultSlider>>(),
  sliderState = ref<SliderState>("idle"),
  orbEnergy = ref(0),
  orbBurst = ref(0),
  gateVisible = ref(true),
  openingGate = ref(false),
  workspaceHold = ref(false),
  vaultEntered = ref(false),
  portalFlash = ref(false);
let unlockRevealTimer: ReturnType<typeof setTimeout> | undefined;
let gateCleanupTimer: ReturnType<typeof setTimeout> | undefined;
const session = ref(""),
  path = ref(""),
  exists = ref(false),
  recovery = ref(false),
  password = ref(""),
  phrase = ref(""),
  savedPhrase = ref(false),
  restoreTarget = ref("");
const items = ref<Item[]>([]),
  text = ref(""),
  field = ref<HTMLTextAreaElement>(),
  screen = ref<"home" | "answer" | "assist" | "visual" | "doc" | "entity" | "graph" | "overview" | "review">("home");
const documentId = ref(""),
  documentCid = ref<number>(),
  source = ref<Hit & { claim?: string }>(),
  answer = ref<Answer>(),
  question = ref(""),
  entity = ref<Entity>(),
  related = ref<Item[]>([]);
const settings = ref(false),
  settingTab = ref("coffre"),
  error = ref(""),
  notice = ref(""),
  busy = ref(""),
  dragging = ref(false),
  mode = ref<"note" | "ask" | null>(null);
const menu = ref<{ item: Item; x: number; y: number }>(),
  deleting = ref<Item>(),
  lastEntry = ref(""),
  recording = ref(false),
  recordSeconds = ref(0),
  revision = ref(0),
  processing = ref(false),
  activeVoice = ref(""),
  ready = ref(false);
const isQuestion = computed(() =>
  mode.value ? mode.value === "ask" : looksLikeQuestion(text.value),
);
const preparing = computed(() => (mode.value ? null : assistKind(text.value)));
const drawing = computed(() => (mode.value ? null : visualKind(text.value)));
const draft = ref<Assist>(),
  task = ref<{ kind: AssistKind; request: string; where: string }>();
let activeDraft = "";
const visual = ref<Visual>(),
  visualAsk = ref<{ kind: VisualKind; request: string; where: string }>();
let activeVisual = 0;
async function runVisual(kind: VisualKind, request: string, spoken = false) {
  if (busy.value) return;
  if (!spoken) horizon.value?.absorb(request);
  const token = session.value,
    stamp = ++activeVisual;
  visual.value = undefined;
  source.value = undefined;
  visualAsk.value = { kind, request, where: currentSpace.value?.path ?? t("app.wholeVaultScope") };
  screen.value = "visual";
  error.value = "";
  notice.value = "";
  busy.value = t("app.busyVisual");
  try {
    const result = await api<Visual>("visual", { kind, request });
    if (token !== session.value || stamp !== activeVisual) return;
    visual.value = result;
    if (request === text.value.trim()) text.value = "";
    mode.value = null;
  } catch (e) {
    if (token === session.value && stamp === activeVisual) {
      fail(e);
      if (screen.value === "visual") screen.value = "home";
    }
  } finally {
    if (token === session.value) busy.value = "";
  }
}
let warmedAt = 0;
/** Les moteurs s'éteignent après 150 s sans usage : cliquer dans la barre les réveille avant la question. */
function warmUp() {
  if (!session.value || busy.value || Date.now() - warmedAt < 60_000) return;
  warmedAt = Date.now();
  void api("warm").catch(() => {});
}
// Le dernier échange, pour « et son rôle ? ». Il reste dans son espace et disparaît au verrouillage.
let lastTurn: { scope: string; question: string; answer: string } | undefined;
const shapes = computed((): [VisualKind, string, typeof Table2][] => [
  ["table", t("app.shapeTable"), Table2],
  ["timeline", t("app.shapeTimeline"), GanttChart],
  ["bars", t("app.shapeBars"), ChartColumn],
]);
const quickTasks = computed((): { kind: AssistKind; label: string; request: string; icon: typeof FileText }[] => [
  { kind: "summary", label: t("app.taskSummary"), request: t("app.taskSummaryRequest"), icon: FileText },
  { kind: "todo", label: t("app.taskTodo"), request: t("app.taskTodoRequest"), icon: ListTodo },
  { kind: "notes", label: t("app.taskNotes"), request: t("app.taskNotesRequest"), icon: NotebookPen },
  { kind: "advice", label: t("app.taskAdvice"), request: t("app.taskAdviceRequest"), icon: Lightbulb },
]);
async function runAssist(kind: AssistKind, request: string, spoken = false) {
  if (busy.value) return;
  if (!spoken) horizon.value?.absorb(request);
  const token = session.value;
  const id = crypto.randomUUID();
  activeDraft = id;
  draft.value = undefined;
  source.value = undefined;
  task.value = { kind, request, where: currentSpace.value?.path ?? t("app.wholeVaultScope") };
  screen.value = "assist";
  error.value = "";
  notice.value = "";
  busy.value = t("app.busyReading");
  try {
    const result = await api<Assist>("assist", { kind, request, id });
    if (token !== session.value || activeDraft !== id) return;
    draft.value = result;
    const spokenDraft = result.lines
      .filter((l) => !l.heading && l.text)
      .map((l) => l.text)
      .join(". ");
    if (spokenDraft) void speakText(spokenDraft, { auto: true });
    if (request === text.value.trim()) text.value = "";
    mode.value = null;
  } catch (e) {
    if (token === session.value && activeDraft === id) {
      fail(e);
      if (screen.value === "assist") screen.value = "home";
    }
  } finally {
    if (token === session.value) busy.value = "";
  }
}
/** Avec un texte dans la barre, il sert de sujet ; sinon on part des derniers dépôts de l'espace. */
function quickTask(item: (typeof quickTasks.value)[number]) {
  const typed = text.value.trim();
  const lead = t(({ summary: "app.leadSummary", todo: "app.leadTodo", notes: "app.leadNotes", advice: "app.leadAdvice" } as const)[item.kind]);
  void runAssist(item.kind, typed ? (assistKind(typed) === item.kind ? typed : `${lead} ${typed}`) : item.request);
}
async function saveDraft(content: string) {
  try {
    await api("draft_save", { text: content });
    notice.value = t("app.draftSaved");
    await refresh();
    schedule(100);
  } catch (e) {
    fail(e);
  }
}
const vaultName = computed(
  () => path.value.split(/[\\/]/).filter(Boolean).at(-1) || t("app.myVault"),
);
const scroller = ref<HTMLElement>();
// L'accueil montre les trois derniers dépôts ; la liste entière s'ouvre à la demande.
const SHOWN_DEPOSITS = 3,
  allDeposits = ref(false);
const places: Partial<Record<string, number>> = {};
// La liste entière des dépôts défile dans sa case : sa hauteur se retient comme celle de la page.
const depositList = ref<HTMLElement>(),
  reviewStart = ref<"noms" | "relations" | "rapprochements">("noms"),
  // La page d'entité ouverte depuis ailleurs (un nom dans un texte, une carte à trancher) ; vide pour la carte seule.
  graphFocus = ref("");
function openReview(tab: "noms" | "relations" | "rapprochements" = "noms") {
  reviewStart.value = tab;
  screen.value = "review";
}
function openGraph(focus = "") {
  if (focus && screen.value !== "graph") backStack.push(screen.value === "doc" ? { id: documentId.value, cid: documentCid.value } : screen.value);
  source.value = undefined;
  graphFocus.value = focus;
  screen.value = "graph";
}
let restoring = 0;
const backStack: ("home" | "answer" | "assist" | "visual" | "entity" | "graph" | "overview" | "review" | { id: string; cid?: number })[] = [];
const unsub: UnlistenFn[] = [];
let workTimer: ReturnType<typeof setTimeout>,
  watchAt = 0,
  working = false,
  workEpoch = 0;
let started = 0;
let rec: MediaRecorder | undefined,
  recTimer: ReturnType<typeof setInterval>,
  micStream: MediaStream | undefined;
let lastCitation: HTMLElement | undefined;
function endRecording() {
  if (rec?.state !== "recording") return;
  horizon.value?.absorb("vocal");
  rec.stop();
}
let lastNoteId = "";
const spaces = ref<Space[]>([]),
  scope = ref(""),
  counts = ref<Counts>({}),
  // L'espace dont on règle l'apparence, et le menu de gauche gardé ouvert.
  dressing = ref(""),
  railPinned = ref(false);
const dressed = computed(() => spaces.value.find((s) => s.id === dressing.value));
async function setLook(op: "space_color" | "space_icon", value: Record<string, string>) {
  try {
    await api(op, value);
    spaces.value = await api<Space[]>("spaces");
  } catch (e) {
    fail(e);
  }
}
const horizon = ref<InstanceType<typeof HorizonField>>();
// La barre flotte au-dessus de la page : on réserve sa hauteur en bas du défilement.
const dock = ref<HTMLElement>(),
  dockHeight = ref(0);
const dockSize = new ResizeObserver(() => (dockHeight.value = dock.value?.offsetHeight ?? 0));
watch(dock, (element) => {
  dockSize.disconnect();
  dockHeight.value = 0;
  if (element) dockSize.observe(element);
});
const currentSpace = computed(() =>
  spaces.value.find((s) => s.id === scope.value),
);
// Le cœur ne renvoie que les dépôts visibles depuis l'Espace ouvert (cloisons comprises).
const asking = ref<{ message: string; accept: () => Promise<void> }>();
// Les compteurs du rail relisent le coffre : on attend une pause avant de les recalculer.
let countTimer: ReturnType<typeof setTimeout> | undefined;
watch(
  [session, spaces, items, revision, screen, settings],
  () => {
    clearTimeout(countTimer);
    countTimer = setTimeout(async () => {
      const token = session.value;
      if (!token || phrase.value) return;
      try {
        const next = await api<Counts>("rail");
        if (token === session.value) counts.value = next;
      } catch {
        // Un compteur absent ne bloque rien ; le prochain changement réessaie.
      }
    }, 900);
  },
);
async function acceptAsk() {
  const pending = asking.value;
  asking.value = undefined;
  try {
    await pending?.accept();
  } catch (e) {
    fail(e);
  }
}
watch(session, async (token) => {
  scope.value = "";
  counts.value = {};
  spaces.value = [];
  if (token) {
    try {
      const list = await api<Space[]>("spaces");
      if (token === session.value) {
        spaces.value = list;
        void api("warm").catch(() => {}); // A question can retry if preloading fails.
      }
    } catch (e) {
      if (token === session.value) fail(e);
    }
  }
});
function selectSpace(id: string) {
  const stay = ["graph", "overview", "review"].includes(screen.value) ? screen.value : undefined;
  scope.value = id;
  activeQuestion = "";
  renaming.value = "";
  dressing.value = "";
  // Rien de l'Espace précédent ne doit rester affiché de ce côté-ci.
  items.value = [];
  answer.value = undefined;
  earlyHits.value = [];
  earlyDraft.value = "";
  question.value = "";
  related.value = [];
  entity.value = undefined;
  lastEntry.value = "";
  home();
  if (stay) screen.value = stay;
  void refresh().catch(fail);
}
type Doomed = { space: Space; items: number; folders: number; sealed: boolean; notes: boolean; leaks: boolean };
const renaming = ref(""),
  newName = ref(""),
  doomed = ref<Doomed>();
async function startRename(s: Space) {
  renaming.value = s.id;
  newName.value = s.name;
  await nextTick();
  document.querySelector<HTMLInputElement>(".space-rename input")?.select();
}
async function rename() {
  try {
    await api("space_rename", { id: renaming.value, name: newName.value });
    renaming.value = "";
    spaces.value = await api<Space[]>("spaces");
  } catch (e) {
    fail(e);
  }
}
async function askDeleteSpace(s: Space) {
  try {
    const c = await api<Omit<Doomed, "space" | "leaks">>("space_contents", { id: s.id });
    const parentSealed = !!spaces.value.find((x) => x.id === s.parent)?.sealed;
    doomed.value = { ...c, space: s, leaks: s.isolated && !parentSealed };
  } catch (e) {
    fail(e);
  }
}
async function deleteSpace(keep: boolean) {
  const target = doomed.value;
  if (!target) return;
  doomed.value = undefined;
  // L'Espace ouvert disparaît-il avec lui ?
  let cursor: Space | undefined = currentSpace.value;
  while (cursor && cursor.id !== target.space.id)
    cursor = spaces.value.find((x) => x.id === cursor!.parent);
  const gone = !!cursor && (!keep || scope.value === target.space.id);
  try {
    await api("space_delete", { id: target.space.id, keep });
    spaces.value = await api<Space[]>("spaces");
    selectSpace(gone ? (target.space.parent ?? "") : scope.value);
    notice.value = t("app.spaceDeleted", { name: target.space.name });
  } catch (e) {
    fail(e);
  }
}
async function createSpace(name: string, isolated: boolean, parent: string, color: string, icon: string) {
  try {
    const id = await api<string>("space_create", { name, isolated, space: parent || null });
    if (color) await api("space_color", { id, color });
    if (icon) await api("space_icon", { id, icon });
    spaces.value = await api<Space[]>("spaces");
    selectSpace(id);
  } catch (e) {
    fail(e);
  }
}
function today() {
  // selectSpace garde l'Aperçu ou le Graphe ouvert : « Aujourd'hui » revient toujours à l'accueil.
  if (scope.value) selectSpace("");
  home();
}
async function setIsolation(isolated: boolean, confirm = false) {
  const id = scope.value;
  try {
    const r = await api<{ confirm?: string } | null>("space_isolate", { id, isolated, confirm });
    if (r?.confirm) {
      asking.value = { message: r.confirm, accept: () => setIsolation(isolated, true) };
      return;
    }
    spaces.value = await api<Space[]>("spaces");
    selectSpace(id);
  } catch (e) {
    fail(e);
  }
}
async function move(id: string, target: string | null, confirm = false) {
  const r = await api<{ confirm?: string } | null>("move", { id, space: target, confirm });
  if (r?.confirm) {
    asking.value = { message: r.confirm, accept: () => move(id, target, true) };
    return;
  }
  await refresh();
  if (!items.value.some((i) => i.id === id)) {
    home();
    notice.value = t("app.movedOut");
  }
}
async function moveTo(id: string, target: string | null) {
  try {
    await move(id, target);
  } catch (e) {
    fail(e);
  }
}
async function pasteImage(event: ClipboardEvent) {
  if (!session.value || phrase.value || settings.value || busy.value) return;
  // La barre du bas est toujours là : y coller une image marche sur toutes les pages.
  if (screen.value !== "home" && screen.value !== "overview" && event.target !== field.value) return;
  const data = event.clipboardData;
  // Un copier de tableur contient texte et image : le collage de texte garde la priorité.
  if (!data || data.types.includes("text/plain")) return;
  const file = [...data.items].find((i) => i.type.startsWith("image/"))?.getAsFile();
  if (!file) return;
  event.preventDefault();
  const extension = ({ "image/png": "png", "image/jpeg": "jpg", "image/webp": "webp", "image/bmp": "bmp" } as Record<string, string>)[file.type];
  if (!extension) return fail(t("app.pasteFormat"));
  const token = session.value;
  busy.value = t("app.busyImage");
  horizon.value?.absorb(t("app.pastedImage"));
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = "";
    for (let i = 0; i < bytes.length; i += 32768)
      binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
    const r = await api<{ id: string; added: boolean }>("paste_image", { data: btoa(binary), extension });
    if (token !== session.value) return;
    await refresh();
    notice.value = r.added
      ? t("app.imageAdded", { where: currentSpace.value?.path ?? vaultName.value })
      : t("app.imageExists");
    schedule(50);
  } catch (e) {
    if (token === session.value) fail(e);
  } finally {
    if (token === session.value) busy.value = "";
  }
}
const sign = { "+": "+", "-": "−", "*": "×", "/": "÷" };
const amount = (n: number) => num(n, { maximumFractionDigits: 2 });
const answerReadout = computed(() => {
  const a = answer.value;
  if (!a) return "";
  if (a.mode === "calcul" && a.calc) return t("app.calcResult", { n: amount(a.calc.result) });
  if (a.mode === "answer") return a.lines.map((l) => l.text).join(" ");
  if (a.written) return a.written.lines.map((l) => l.text).join(" ");
  return serverText(a.summary ?? "");
});
// Annoncée aux lecteurs d'écran quand la réponse arrive, sans déplacer le focus.
const answerSpoken = computed(() => {
  const text = answerReadout.value;
  return text ? t("app.answerReady", { text }) : "";
});
function readCurrentAnswer() {
  if (!kokoroReady.value) {
    showSettings("modeles");
    return;
  }
  if (speaking.value || synthesizing.value) {
    stopSpeaking();
    return;
  }
  if (answerReadout.value) void speakText(answerReadout.value);
}
const writtenLabels = computed(() => ({
  check: t("app.writtenCheck"),
  near: t("app.writtenNear"),
  missing: t("app.writtenMissing"),
}));
function equation(a: Answer) {
  const c = a.calc!;
  return c.terms.map((term) => amount(term.value)).join(` ${sign[c.op]} `) + " = " + amount(c.result);
}
async function saveNotebook() {
  const a = answer.value;
  if (!a) return;
  const entries =
    a.mode === "calcul"
      ? a.calc!.terms.flatMap((term) =>
          term.index === null ? [] : [{ text: t("app.readHere", { equation: equation(a), value: amount(term.value) }), hit: a.hits[term.index] }],
        )
      : a.mode === "answer"
      ? a.lines.flatMap((l) =>
          l.verified && l.index !== null
            ? [{ text: l.text, hit: a.hits[l.index] }]
            : [],
        )
      : [];
  try {
    const id = await api<string>("notebook", {
      question: question.value,
      entries: entries.map(({ text, hit }) => ({
        text,
        source: hit.id,
        cid: hit.cid,
        quote: hit.text,
      })),
    });
    await refresh();
    showDoc(id);
  } catch (e) {
    fail(e);
  }
}

function api<T>(op: string, args = {}) {
  return call<T>(op, {
    space: scope.value || null,
    ...args,
    session: session.value,
  });
}
function fail(e: unknown) {
  error.value = errorText(e);
}
async function inspect(p?: string) {
  const r = await call<{ path: string; exists: boolean; remembered: boolean }>(
    "inspect",
    p ? { path: p } : {},
  );
  path.value = r.path;
  exists.value = r.exists;
  remembered.value = r.remembered;
  ready.value = true;
}
async function chooseDir(restore = false) {
  try {
    const dir = await open({
      directory: true,
      title: restore
        ? t("app.pickBackup")
        : t("app.pickVault"),
    });
    if (!dir) return;
    if (restore) {
      const target = await open({
        directory: true,
        title: t("app.pickRestoreTarget"),
      });
      if (!target) return;
      restoreTarget.value = target;
    } else restoreTarget.value = "";
    await inspect(dir);
    if (restore && !exists.value) {
      restoreTarget.value = "";
      throw Error(t("app.notBackup"));
    }
    error.value = "";
    password.value = "";
    recovery.value = false;
  } catch (e) {
    fail(e);
  }
}
async function unlock(useKeychain = false) {
  if (busy.value || openingGate.value) return;
  if (!useKeychain && !password.value.trim()) {
    slider.value?.bounceError();
    document.querySelector<HTMLInputElement>("#secret")?.focus();
    return;
  }
  busy.value = exists.value ? t("app.busyOpening") : t("app.busyCreating");
  sliderState.value = "unlocking";
  error.value = "";
  const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  // Glissement fluide de gauche à droite garanti (même avec Entrée ou le trousseau), en parallèle du déchiffrement.
  const glide = slider.value ? slider.value.glideToLock(620) : Promise.resolve();
  try {
    const [r] = await Promise.all([
      call<Opened>(
        useKeychain
          ? "keychain"
          : restoreTarget.value
            ? "restore"
            : exists.value
              ? "unlock"
              : "create",
        {
          path: path.value,
          password: password.value,
          recovery: recovery.value,
          target: restoreTarget.value,
        },
      ),
      glide,
    ]);
    sliderState.value = "unlocked";
    orbBurst.value++;
    password.value = "";
    exists.value = true;
    restoreTarget.value = "";
    recovery.value = false;
    screen.value = "home";
    watchAt = 0;

    if (reduced || r.phrase) {
      session.value = r.session;
      path.value = r.path;
      items.value = r.items;
      phrase.value = r.phrase ?? "";
      savedPhrase.value = false;
      gateVisible.value = false;
      openingGate.value = false;
      workspaceHold.value = false;
      vaultEntered.value = true;
      sliderState.value = "idle";
      orbEnergy.value = 0;
      if (!phrase.value) {
        schedule(50);
        await focusField();
        offerGuide();
      }
      return;
    }

    // Monte l'espace de travail silencieusement derrière l'écran d'entrée pendant le clic d'ouverture,
    // afin que les données SQLite soient déjà prêtes avant le fondu portail (zéro saccade, zéro saut).
    workspaceHold.value = true;
    vaultEntered.value = false;
    gateVisible.value = true;
    session.value = r.session;
    path.value = r.path;
    items.value = r.items;
    phrase.value = "";
    savedPhrase.value = false;

    await new Promise((res) => setTimeout(res, 320));

    // Enchaîne sur une seule frame GPU : le portail s'ouvre en même temps que le tableau de bord glisse en place.
    await new Promise<void>((res) => requestAnimationFrame(() => requestAnimationFrame(() => res())));
    openingGate.value = true;
    workspaceHold.value = false;
    vaultEntered.value = true;
    portalFlash.value = true;

    clearTimeout(unlockRevealTimer);
    unlockRevealTimer = setTimeout(() => {
      portalFlash.value = false;
    }, 780);

    clearTimeout(gateCleanupTimer);
    gateCleanupTimer = setTimeout(() => {
      gateVisible.value = false;
      openingGate.value = false;
      sliderState.value = "idle";
      orbEnergy.value = 0;
      schedule(50);
      void focusField();
      offerGuide();
    }, 560);
  } catch (e) {
    sliderState.value = "error";
    orbEnergy.value = 0;
    fail(e);
    window.setTimeout(() => {
      if (sliderState.value === "error") sliderState.value = "idle";
    }, 500);
  } finally {
    busy.value = "";
  }
}
async function confirmPhrase() {
  if (!savedPhrase.value) return;
  phrase.value = "";
  schedule(50);
  await focusField();
  offerGuide();
}
// Le guide d'accueil : proposé une fois, sur un coffre vide ; il se rejoue depuis les Réglages.
const GUIDE = "ka-guide-done";
const guide = ref(false),
  guideAnswers = ref(0),
  guideAnswer = ref<"found" | "missing">();
function offerGuide() {
  let done = false;
  try {
    done = localStorage.getItem(GUIDE) === "1";
  } catch {
    /* stockage indisponible : on propose le guide */
  }
  if (!done && !items.value.length) guide.value = true;
}
function closeGuide() {
  guide.value = false;
  try {
    localStorage.setItem(GUIDE, "1");
  } catch {
    /* rien à garder */
  }
  void focusField();
}
function replayGuide() {
  settings.value = false;
  home();
  guide.value = true;
}
watch(answer, (a) => {
  if (!guide.value || !a) return;
  guideAnswer.value = a.mode === "missing" || (a.mode !== "answer" && a.mode !== "calcul" && !a.lines.length && a.written?.kind !== "check") ? "missing" : "found";
  guideAnswers.value++;
});
const earlyHits = ref<Hit[]>([]);
// Ce que le rédacteur écrit, avant vérification : affiché en gris, jamais gardé comme réponse.
const earlyDraft = ref("");
function draftText(raw: string) {
  return raw.replace(/\[\s*P\s*\d+(?:\s*[,;]\s*P?\s*\d+)*\s*\]/g, "").replace(/PAS_TROUVE/g, "").replace(/\s+([.,;:!?])/g, "$1").trim();
}
let activeQuestion = "";
// Un vocal pris pour une question n'est pas enregistré : on garde de quoi le faire après coup.
const spokenAsked = ref<{ heard: string; space: string; data: string; started: number; transcript: unknown }>();
// La question à laquelle la réponse affichée répond, pour les pouces.
const answered = ref<{ id: string; space: string; question: string; previous?: { question: string; answer: string } }>();
function clearUI() {
  earlyHits.value = [];
  earlyDraft.value = "";
  activeQuestion = "";
  workEpoch++;
  activeVoice.value = "";
  clearTimeout(workTimer);
  workTimer = undefined as unknown as ReturnType<typeof setTimeout>;
  working = false;
  processing.value = false;
  cancelRecording();
  stopSpeaking();
  session.value = "";
  text.value = "";
  items.value = [];
  source.value = undefined;
  answer.value = undefined;
  draft.value = undefined;
  task.value = undefined;
  visual.value = undefined;
  visualAsk.value = undefined;
  activeVisual++;
  activeDraft = "";
  lastTurn = undefined;
  phrase.value = "";
  password.value = "";
  sliderState.value = "idle";
  gateVisible.value = true;
  openingGate.value = false;
  workspaceHold.value = false;
  vaultEntered.value = false;
  portalFlash.value = false;
  clearTimeout(unlockRevealTimer);
  clearTimeout(gateCleanupTimer);
  orbEnergy.value = 0;
  screen.value = "home";
  settings.value = false;
  menu.value = undefined;
  deleting.value = undefined;
  related.value = [];
  entity.value = undefined;
  question.value = "";
  lastEntry.value = "";
  spokenAsked.value = undefined;
  allDeposits.value = false;
  notice.value = "";
  error.value = "";
  busy.value = "";
  asking.value = undefined;
  doomed.value = undefined;
  renaming.value = "";
  dressing.value = "";
  guide.value = false;
  backStack.length = 0;
}
async function lock() {
  if (!session.value) return;
  try {
    await api("lock");
    clearUI();
    await inspect();
    void refreshKokoroReady();
  } catch (e) {
    fail(e);
  }
}
async function focusField() {
  await nextTick();
  field.value?.focus();
}
function home() {
  stopSpeaking();
  menu.value = undefined;
  settings.value = false;
  source.value = undefined;
  screen.value = "home";
  graphFocus.value = "";
  backStack.length = 0;
  void focusField();
}
watch(scope, () => (allDeposits.value = false));
watch(
  screen,
  (next, previous) => {
    if (previous === "answer" || previous === "assist") {
      if (next !== previous) stopSpeaking();
    }
    if (previous !== "doc") places[previous] = scroller.value?.scrollTop ?? 0;
    if (previous === "home") places.deposits = depositList.value?.scrollTop ?? 0;
  },
  { flush: "pre" },
);
/** Une liste qui se recharge n'a pas tout de suite sa hauteur : on réessaie un court moment. */
function restorePlace(name: string) {
  const wanted = places[name] ?? 0,
    stamp = ++restoring;
  let left = 30;
  const set = () => {
    const box = scroller.value;
    if (!box || stamp !== restoring || screen.value !== name) return;
    box.scrollTop = wanted;
    const list = name === "home" ? depositList.value : undefined;
    if (list) list.scrollTop = places.deposits ?? 0;
    const short = Math.abs(box.scrollTop - wanted) > 2 || (!!list && Math.abs(list.scrollTop - (places.deposits ?? 0)) > 2);
    if (short && left-- > 0) setTimeout(set, 50);
  };
  void nextTick(set);
}
function closeSource() {
  source.value = undefined;
  void nextTick(() => lastCitation?.focus());
}
function back() {
  if (dressing.value) dressing.value = "";
  else if (doomed.value) doomed.value = undefined;
  else if (asking.value) asking.value = undefined;
  else if (deleting.value) deleting.value = undefined;
  else if (menu.value) menu.value = undefined;
  else if (settings.value) settings.value = false;
  else if (source.value) closeSource();
  else if (screen.value === "doc" || screen.value === "entity" || (screen.value === "graph" && graphFocus.value)) {
    graphFocus.value = "";
    let previous = backStack.pop() ?? "home";
    // Une réponse effacée entre-temps ne laisse pas un écran vide.
    if (previous === "answer" && !answer.value) previous = "home";
    if (typeof previous === "string") {
      screen.value = previous;
      restorePlace(previous);
    } else {
      documentId.value = previous.id;
      documentCid.value = previous.cid;
      screen.value = "doc";
    }
  } else home();
}
function showDoc(id: string, cid?: number) {
  if (screen.value !== "doc") backStack.push(screen.value);
  else if (id !== documentId.value || cid !== documentCid.value)
    backStack.push({ id: documentId.value, cid: documentCid.value });
  source.value = undefined;
  menu.value = undefined;
  documentId.value = id;
  documentCid.value = cid;
  restoring++;
  screen.value = "doc";
  // Un document s'ouvre par son début, pas à la hauteur de la liste qu'on quitte.
  if (cid === undefined) void nextTick(() => scroller.value && (scroller.value.scrollTop = 0));
}
async function showEntity(e: Entity) {
  // Un nom cliqué dans un texte ouvre sa page dans le graphe ; la liste simple reste en secours.
  if (e.label && e.norm) return openGraph(`${e.label}:${e.norm}`);
  try {
    related.value = await api<Item[]>("entity", e);
    entity.value = e;
    source.value = undefined;
    if (screen.value !== "doc" && screen.value !== "entity")
      backStack.push(screen.value);
    screen.value = "entity";
  } catch (ex) {
    fail(ex);
  }
}
function showSource(hit: Hit, event: MouseEvent, claim?:string) {
  lastCitation = event.currentTarget as HTMLElement;
  source.value = {...hit,claim};
}
function showSettings(tab = "coffre") {
  settingTab.value = tab;
  settings.value = true;
  error.value = "";
}
async function refresh() {
  const token = session.value,
    space = scope.value;
  const rows = await api<Item[]>("list");
  if (token === session.value && space === scope.value) items.value = rows;
}
function schedule(delay = 500) {
  clearTimeout(workTimer);
  if (session.value && !phrase.value)
    workTimer = setTimeout(() => void work(), delay);
}
async function work() {
  if (working || busy.value || !session.value) {
    schedule(1000);
    return;
  }
  const epoch = workEpoch;
  working = true;
  let again = false;
  try {
    if (Date.now() - watchAt > 30000) {
      watchAt = Date.now();
      const r = await api<{ added: number; updated: number; remaining: number } | null>("watch_scan");
      if (r?.added || r?.updated) await refresh();
      // Un gros dossier arrive par lots : le lot suivant est lu sans attendre 30 s.
      if (r?.remaining) watchAt = 0;
    }
    if (epoch !== workEpoch) return;
    processing.value = true;
    again = await api<boolean>("work");
    if (again && epoch === workEpoch) {
      await refresh();
      revision.value++;
    }
  } catch (e) {
    if (epoch === workEpoch) fail(e);
  } finally {
    if (epoch === workEpoch) {
      working = false;
      processing.value = false;
      activeVoice.value = "";
      schedule(again ? 250 : 12000);
    }
  }
}
async function submit(
  force?: "ask" | "note",
  override?: string,
  excludeItem?: string,
  spoken = false,
) {
  const value = (override ?? text.value).trim();
  if (!value || busy.value) return;
  const shape = !force && !mode.value ? visualKind(value) : null;
  if (shape) return runVisual(shape, value, spoken);
  const wanted = !force && !mode.value ? assistKind(value) : null;
  if (wanted) return runAssist(wanted, value, spoken);
  // Un vocal a déjà joué son aspiration au clic sur le bouton.
  if (!spoken) horizon.value?.absorb(value);
  const ask = force ? force === "ask" : isQuestion.value;
  const token = session.value;
  error.value = "";
  notice.value = "";
  lastEntry.value = "";
  busy.value = ask ? t("app.busySearching") : t("app.busySaving");
  try {
    if (ask) {
      question.value = value;
      source.value = undefined;
      screen.value = "answer";
      answer.value = undefined;
      earlyHits.value = [];
      earlyDraft.value = "";
      const request = crypto.randomUUID();
      activeQuestion = request;
      const previous = lastTurn?.scope === scope.value ? { question: lastTurn.question, answer: lastTurn.answer } : undefined;
      const asked = scope.value;
      const a = await api<Answer>("ask", { question: value, excludeItem, request, previous });
      if (token !== session.value || activeQuestion !== request) return;
      answered.value = { id: request, space: asked, question: value, previous };
      answer.value = a;
      if (answerReadout.value) void speakText(answerReadout.value, { auto: true });
      lastTurn = { scope: asked, question: a.understood ?? value, answer: (a.mode === "answer" ? a.lines : a.written?.kind === "check" ? a.written.lines : []).map((l) => l.text).join(" ") };
      earlyHits.value = [];
      earlyDraft.value = "";
      activeQuestion = "";
    } else {
      lastNoteId = await api<string>("note", { text: value });
      if (token !== session.value) return;
      await refresh();
      lastEntry.value = value;
      schedule(100);
    }
    // Une question dictée ne doit pas effacer un texte en cours de saisie.
    if (!override || override === text.value.trim()) text.value = "";
    mode.value = null;
    if (!ask) await focusField();
  } catch (e) {
    if (token === session.value) {
      fail(e);
      screen.value = "home";
      text.value = value;
    }
  } finally {
    if (token === session.value) busy.value = "";
  }
}
async function keepAsVocal() {
  const spoken = spokenAsked.value;
  if (!spoken || busy.value) return;
  const token = session.value;
  busy.value = t("app.busySavingVoice");
  try {
    const id = await api<string>("record", { data: spoken.data, started: spoken.started, space: spoken.space || null, transcript: spoken.transcript });
    if (token !== session.value) return;
    spokenAsked.value = undefined;
    await refresh();
    showDoc(id);
    schedule(1);
  } catch (e) {
    if (token === session.value) fail(e);
  } finally {
    if (token === session.value) busy.value = "";
  }
}
async function renamedNote() {
  await refresh();
  schedule(20);
}
async function askInstead() {
  if (!lastNoteId || !lastEntry.value || busy.value) return;
  const original = lastEntry.value;
  try {
    await api("delete", { id: lastNoteId });
    lastNoteId = "";
    lastEntry.value = "";
    text.value = original;
    await refresh();
    await submit("ask", original);
  } catch (e) {
    fail(e);
  }
}
async function importPaths(paths: string[]) {
  if (!paths.length || busy.value) return;
  horizon.value?.absorb(paths.map((p) => p.split(/[\\/]/).pop()).join(" "));
  const token = session.value;
  busy.value = t("app.busyImporting");
  error.value = "";
  notice.value = "";
  try {
    const r = await api<{
      added: number;
      duplicates: number;
      skipped: string[];
    }>("import", { paths });
    if (token !== session.value) return;
    await refresh();
    home();
    lastEntry.value = "";
    const messages = [];
    if (r.duplicates) messages.push(t("app.duplicates", { n: r.duplicates }));
    if (r.skipped.length)
      messages.push(t("app.skipped", { files: r.skipped.map(serverText).join(" · ") }));
    notice.value = messages.join(" ");
    schedule(50);
  } catch (e) {
    if (token === session.value) fail(e);
  } finally {
    if (token === session.value) busy.value = "";
  }
}
async function pick(folder = false) {
  try {
    const r = await open({
      directory: folder,
      multiple: !folder,
      title: folder
        ? t("app.pickFolder")
        : t("app.pickFiles"),
    });
    if (r) await importPaths(Array.isArray(r) ? r : [r]);
  } catch (e) {
    fail(e);
  }
}
function context(item: Item, event: MouseEvent | KeyboardEvent) {
  event.preventDefault();
  const b = (event.currentTarget as HTMLElement).getBoundingClientRect();
  menu.value = {
    item,
    x: Math.min(
      innerWidth - 180,
      event instanceof MouseEvent ? event.clientX : b.left,
    ),
    y: Math.min(
      innerHeight - 140,
      event instanceof MouseEvent ? event.clientY : b.bottom,
    ),
  };
}
async function exportItem(i: Item) {
  menu.value = undefined;
  try {
    const d = await api<Doc>("document", { id: i.id });
    const target = await save({
      defaultPath:
        i.kind === "note"
          ? i.title.replace(/[<>:"/\\|?*]/g, " ").slice(0, 70) + ".md"
          : d.original,
      title: t("app.exportPlain"),
    });
    if (target) await api("export", { id: i.id, target });
  } catch (e) {
    fail(e);
  }
}
async function remove() {
  if (!deleting.value) return;
  try {
    const id = deleting.value.id;
    await api("delete", { id });
    deleting.value = undefined;
    answer.value = undefined;
    source.value = undefined;
    lastEntry.value = "";
    for (let i = backStack.length - 1; i >= 0; i--) {
      const entry = backStack[i];
      if (typeof entry !== "string" && entry.id === id) backStack.splice(i, 1);
    }
    await refresh();
    // Depuis la fiche, on revient là d'où l'on venait, à la même hauteur ; depuis une liste, on y reste.
    if (screen.value === "doc" && documentId.value === id) back();
    else if (screen.value === "answer") home();
    else revision.value++;
  } catch (e) {
    fail(e);
  }
}
async function editedVoice() {
  await refresh();
  if (screen.value === "answer" && source.value) {
    const id = source.value.id;
    home();
    showDoc(id);
  }
  answer.value = undefined;
  schedule(20);
}
async function resetDone(next: Opened) {
  clearUI();
  session.value = next.session;
  path.value = next.path;
  items.value = next.items;
  watchAt = 0;
  lastNoteId = "";
  mode.value = null;
  notice.value = t("app.resetDone");
  schedule(100);
  await focusField();
}
async function retry(id: string) {
  try {
    await api("retry", { id });
    await refresh();
    showDoc(id);
    schedule(20);
  } catch (e) {
    fail(e);
  }
}
function cancelRecording() {
  if (rec) {
    rec.onstop = null;
    if (rec.state !== "inactive") rec.stop();
    rec = undefined;
  }
  micStream?.getTracks().forEach((track) => track.stop());
  micStream = undefined;
  clearInterval(recTimer);
  recording.value = false;
}
async function mic() {
  if (busy.value || recording.value) return;
  const space = scope.value;
  busy.value = t("app.busyMic");
  error.value = "";
  const token = session.value;
  try {
    micStream = await navigator.mediaDevices.getUserMedia({ audio: true });
    if (token !== session.value) {
      cancelRecording();
      return;
    }
    rec = new MediaRecorder(micStream);
    const chunks: BlobPart[] = [];
    rec.ondataavailable = (e) => {
      if (e.data.size) chunks.push(e.data);
    };
    rec.onstop = async () => {
      const blob = new Blob(chunks, { type: rec?.mimeType });
      cancelRecording();
      if (token !== session.value) return;
      try {
        const bytes = new Uint8Array(await blob.arrayBuffer());
        let binary = "";
        for (let i = 0; i < bytes.length; i += 32768)
          binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
        if (!bytes.length)
          throw Error(t("app.micSilent"));
        const data = btoa(binary);
        busy.value = t("app.busyTranscribing");
        let transcript: { passages: { text: string }[]; warning?: string } | undefined;
        try {
          transcript = await api("dictate", { data, details: true });
        } catch {
          // Préserver le son même si le moteur local est indisponible.
        }
        if (session.value !== token) return;
        const heard = transcript?.passages.map(p => p.text.trim()).join(" ").trim();
        if (transcript && !heard) throw Error(t("app.noSpeech"));
        const spokenVisual = heard && space === scope.value ? visualKind(heard) : null;
        if (spokenVisual) {
          busy.value = "";
          await runVisual(spokenVisual, heard!, true);
          return;
        }
        const spokenTask = heard && space === scope.value ? assistKind(heard) : null;
        if (spokenTask) {
          busy.value = "";
          await runAssist(spokenTask, heard!, true);
          return;
        }
        if (heard && looksLikeQuestion(heard) && space === scope.value) {
          busy.value = "";
          spokenAsked.value = { heard, space, data, started, transcript };
          await submit("ask", heard, undefined, true);
          return;
        }
        const id = await api<string>("record", { data, started, space: space || null, transcript });
        if (session.value !== token || space !== scope.value) return;
        await refresh();
        if (session.value !== token) return;
        showDoc(id);
        schedule(1);
      } catch (e) {
        if (session.value === token) fail(e);
      } finally {
        if (session.value === token) busy.value = "";
      }
    };
    rec.onerror = () => {
      cancelRecording();
      fail(t("app.micInterrupted"));
    };
    started = Math.floor(Date.now() / 1000);
    rec.start();
    busy.value = "";
    recordSeconds.value = 0;
    recording.value = true;
    recTimer = setInterval(() => recordSeconds.value++, 1000);
  } catch (e) {
    cancelRecording();
    if (session.value === token) busy.value = "";
    fail(t("app.micUnavailable") + " " + errorText(e));
  }
}
function key(e: KeyboardEvent) {
  if (e.key === "Escape") {
    if (document.querySelector('[role="menu"][data-state="open"]')) return;
    e.preventDefault();
    if (recording.value) cancelRecording();
    else back();
    return;
  }
  if (!session.value || phrase.value) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    home();
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") {
    e.preventDefault();
    void pick(e.shiftKey);
  }
  if (e.key === "Tab") {
    // La fenêtre modale la plus haute garde le focus : réglages, confirmations, source, guide.
    const modals = document.querySelectorAll<HTMLElement>('[aria-modal="true"]');
    const region = modals[modals.length - 1];
    if (region && !region.contains(document.activeElement)) {
      e.preventDefault();
      region.querySelector<HTMLElement>('button:not(:disabled),input,select,textarea,[tabindex="0"]')?.focus();
      return;
    }
    const buttons = region?.querySelectorAll<HTMLElement>(
      'button:not(:disabled),input,select,textarea,audio,[tabindex="0"]',
    );
    if (buttons?.length) {
      const first = buttons[0],
        last = buttons[buttons.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }
}
onMounted(async () => {
  window.addEventListener("keydown", key);
  window.addEventListener("paste", pasteImage);
  try {
    await inspect();
    void refreshKokoroReady();
    unsub.push(await listen<{ id: string; part: number; parts: number }>("assist-progress", ({ payload }) => {
      if (payload.id === activeDraft && screen.value === "assist" && payload.parts > 1)
        busy.value = t("app.busyReadingPart", { part: payload.part, parts: payload.parts });
    }));
    unsub.push(await listen<{request:string; hits:Hit[]}>("question-sources", ({payload}) => {
      if (activeQuestion && payload.request === activeQuestion && screen.value === "answer") {
        earlyHits.value = payload.hits;
        earlyDraft.value = "";
        busy.value = t("app.busyVerifying");
      }
    }));
    unsub.push(await listen<{request:string; text:string}>("question-draft", ({payload}) => {
      if (activeQuestion && payload.request === activeQuestion && screen.value === "answer") {
        earlyDraft.value = draftText(payload.text);
        busy.value = t("app.busyDrafting");
      }
    }));
    unsub.push(
      await listen<{ id: string; session: string }>(
        "voice-analysis",
        ({ payload }) => {
          if (payload.session === session.value) activeVoice.value = payload.id;
        },
      ),
    );
    unsub.push(
      await getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (!session.value || phrase.value) return;
        if (payload.type === "enter" || payload.type === "over")
          dragging.value = true;
        else {
          dragging.value = false;
          if (payload.type === "drop") void importPaths(payload.paths);
        }
      }),
    );
    unsub.push(
      await listen("capture", () => {
        if (session.value) home();
        else
          void nextTick(() =>
            document.querySelector<HTMLInputElement>("#secret")?.focus(),
          );
      }),
    );
    unsub.push(
      await listen("conceal", () => {
        clearUI();
        void inspect();
      }),
    );
  } catch (e) {
    fail(e);
  }
});
onBeforeUnmount(() => {
  unsub.forEach((f) => f());
  window.removeEventListener("keydown", key);
  window.removeEventListener("paste", pasteImage);
  dockSize.disconnect();
  clearTimeout(countTimer);
  clearTimeout(workTimer);
  cancelRecording();
  stopSpeaking();
});
</script>
<template>
  <div
    class="shell"
    :style="{ '--dock-height': dockHeight + 'px' }"
    :class="{
      railed: session && !phrase,
      'rail-pinned': railPinned && session && !phrase,
      'vault-stage-hold': workspaceHold,
      'vault-entered': vaultEntered,
    }"
    @click.self="menu = undefined"
  >
    <div v-if="portalFlash" class="vault-reveal-flash" aria-hidden="true" />
    <TitleBar @home="session && home()" @error="fail" />
    <Startup />
    <SpaceRail
      v-if="session && !phrase"
      :spaces="spaces"
      :scope="scope"
      :counts="counts"
      :today="!scope && screen === 'home' && !settings"
      :graph="screen === 'graph'"
      :settings="settings"
      @today="today"
      @select="selectSpace"
      @create="createSpace"
      @pinned="railPinned = $event"
      @manage="(s, action) => {
        if (action === 'delete') return askDeleteSpace(s);
        if (action === 'color') { dressing = s.id; return; }
        selectSpace(s.id); home(); settings = false; startRename(s);
      }"
      @links="
        home();
        openGraph();
      "
      @settings="showSettings()"
    />

    <div
      v-if="!session || gateVisible"
      class="entry-stage"
      :class="{ 'is-opening': openingGate }"
    >
      <main class="entry entry-gate" :class="{ 'is-opening': openingGate }">
      <template v-if="ready"><EntryOrb :energy="orbEnergy" :burst="orbBurst" />
        <section class="entry-panel">
        <h1>
          <MagicText
            :text="
              restoreTarget
                ? t('app.restoreVault')
                : exists
                  ? t('app.openVault')
                  : t('app.createVault')
            "
          />
        </h1>
        <p v-if="!exists" class="intro">
          <MagicText :text="t('app.createIntro')" />
        </p>
        <form @submit.prevent="unlock(false)">
          <label for="secret">
            <MagicText :text="recovery ? t('app.recoveryPhrase') : t('app.password')" />
          </label>
          <input
            id="secret"
            v-model="password"
            :type="recovery ? 'text' : 'password'"
            :autocomplete="exists ? 'current-password' : 'new-password'"
            :placeholder="
              recovery
                ? t('app.recoveryPlaceholder')
                : exists
                  ? t('app.passwordPlaceholder')
                  : t('app.newPasswordPlaceholder')
            "
            required
            autofocus
            :minlength="exists || recovery ? 1 : 10"
            spellcheck="false"
            @keydown.enter.prevent="unlock(false)"
          />
          <VaultSlider
            ref="slider"
            :state="sliderState"
            :disabled="!!busy && sliderState === 'idle'"
            :label="
              restoreTarget
                ? t('app.restore')
                : exists
                  ? t('app.slideUnlock')
                  : t('app.createVaultButton')
            "
            :busy-label="busy || (exists ? t('app.busyOpening') : t('app.busyCreating'))"
            :unlocked-label="t('app.vaultOpened')"
            @progress="orbEnergy = $event"
            @trigger="unlock(false)"
          />
        </form>
        <div v-fluid="{ items: 'button' }" class="entry-links">
          <button v-if="remembered && !restoreTarget" class="entry-link-wide" @click="unlock(true)">
            <KeyRound :size="14" aria-hidden="true" />
            <MagicText :text="t('app.openWithKeychain')" />
          </button>
          <button @click="chooseDir(false)">
            <FolderOpen :size="14" aria-hidden="true" />
            <MagicText :text="exists ? t('app.switchVault') : t('app.chooseFolder')" />
          </button>
          <button @click="chooseDir(true)">
            <ArchiveRestore :size="14" aria-hidden="true" />
            <MagicText :text="t('app.restoreBackup')" />
          </button>
          <button
            v-if="exists"
            class="entry-link-wide"
            @click="
              recovery = !recovery;
              password = '';
            "
          >
            <KeyRound v-if="recovery" :size="14" aria-hidden="true" />
            <LifeBuoy v-else :size="14" aria-hidden="true" />
            <MagicText :text="recovery ? t('app.usePassword') : t('app.forgotPassword')" />
          </button>
        </div>
        <div v-fluid="{ items: 'button', selected: 'button[aria-pressed=true]' }" class="entry-languages" role="group" :aria-label="t('settings.languageTitle')">
          <Languages :size="15" aria-hidden="true"/>
          <button v-for="l in locales" :key="l.code" :lang="l.code" :aria-pressed="locale === l.code" @click="setLocale(l.code)">{{l.name}}</button>
        </div></section></template
      >
      </main>
    </div>

    <div v-if="session" ref="scroller" class="scroll">
    <main v-if="phrase" class="entry">
      <div class="eyeline">{{ t("app.recovery") }}</div>
      <h1>{{ t("app.keepWords") }}</h1>
      <p class="intro">{{ t("app.keepWordsIntro") }}</p>
      <div class="phrase">{{ phrase }}</div>
      <label class="check"
        ><input type="checkbox" v-model="savedPhrase" /> {{ t("app.savedPhrase") }}</label
      ><button class="primary" :disabled="!savedPhrase" @click="confirmPhrase">
        {{ t("app.openTheVault") }}
      </button>
    </main>
    <template v-else>
      <main v-if="screen === 'home'" class="home" :class="{ expanded: allDeposits }">
        <div class="home-head">
        <div class="home-title">
          <div class="home-name">{{ currentSpace?.path ?? t('app.wholeVault') }}</div>
          <h1>{{ t("app.homeTitle") }}<span class="period">.</span></h1>
        </div>
        <div class="home-actions">
        <div v-fluid="{ items: 'button.control' }" class="space-bar">
          <form v-if="currentSpace && renaming === currentSpace.id" class="space-rename" @submit.prevent="rename">
            <input v-model="newName" maxlength="100" required :aria-label="t('app.newName')" @keydown.esc.stop.prevent="renaming = ''">
            <button class="control">{{ t("common.ok") }}</button>
            <button type="button" class="control" @click="renaming = ''">{{ t("common.cancel") }}</button>
          </form>
          <template v-else>
            <button class="control" @click="screen = 'overview'"><LayoutDashboard :size="14" aria-hidden="true" />{{ t("app.overview") }}</button>
            <button class="control" @click="openReview()"><ListChecks :size="14" aria-hidden="true" />{{ t("app.toReview") }}<b v-if="counts[scope]?.pending" class="count">{{ counts[scope].pending }}</b></button>
            <template v-if="currentSpace">
              <span v-if="currentSpace.sealed" class="sealed"><Lock :size="13" aria-hidden="true" />{{ t("app.isolated") }}</span>
              <button class="control" @click="setIsolation(!currentSpace.isolated)">
                {{ currentSpace.isolated ? t("app.unisolate") : t("app.isolate") }}
              </button>
              <button class="control icon-only look" :aria-label="t('app.iconColor')" :title="t('app.iconColor')" @click="dressing = currentSpace.id"><SpaceMark :name="currentSpace.name" :color="spaceColor(currentSpace)" :icon="currentSpace.icon" /></button>
              <button class="control icon-only" :aria-label="t('common.rename')" :title="t('common.rename')" @click="startRename(currentSpace)"><Pencil :size="14" aria-hidden="true" /></button>
              <button class="control icon-only" :aria-label="t('common.delete')" :title="t('common.delete')" @click="askDeleteSpace(currentSpace)"><Trash2 :size="14" aria-hidden="true" /></button>
            </template>
          </template>
        </div>
        <div v-fluid="{ items: 'button.control' }" class="assist-bar" role="group" :aria-label="t('app.prepareWithAI')">
          <button v-for="item in quickTasks" :key="item.kind" class="control" :disabled="!!busy || !items.length" @click="quickTask(item)"><component :is="item.icon" :size="14" aria-hidden="true" />{{ item.label }}</button>
        </div>
        <VoiceActivity v-if="activeVoice" :active="true" />
        </div>
        </div>
        <!-- Chaque bloc suit l'espace affiché. La grille les place : rappels, dépôts et à faire, graphe et bloc-notes. -->
        <HomeTasks :key="'taches:' + session + ':' + scope" :session="session" :space="scope" :revision="revision" :sealed="!!currentSpace?.sealed" @source="(id) => showDoc(id)" @everything="today" />
        <section class="panel recent">
          <header class="recent-head">
            <h2>{{ t("app.latestItems") }}</h2>
            <button
              v-if="items.length > SHOWN_DEPOSITS"
              class="control"
              :aria-expanded="allDeposits"
              @click="allDeposits = !allDeposits"
            >
              {{ allDeposits ? t("app.collapse") : t("app.seeAllItems", { n: items.length }) }}
            </button>
          </header>
          <p v-if="!items.length" class="empty">
            {{ t("app.emptyVault") }}
          </p>
          <div v-if="items.length" ref="depositList" v-fluid="{ items: '.deposit-row' }" class="deposits">
            <DepositRow
              v-for="i in allDeposits ? items : items.slice(0, SHOWN_DEPOSITS)"
              :key="i.id"
              :item="i"
              :processing="processing"
              @open="showDoc(i.id)"
              @context="(event) => context(i, event)"
              @export="exportItem(i)"
              @remove="deleting = i"
            />
          </div>
        </section>
        <HomeGraph
          :key="'carte:' + session + ':' + scope"
          :session="session"
          :space="scope"
          :revision="revision"
          :count="items.length"
          @explore="openGraph()"
          @review="openReview"
          @changed="renamedNote"
          @source="showDoc"
        />
        <HomeNotes :key="'bloc:' + session + ':' + scope" :session="session" :space="scope" />
      </main>
      <main v-else-if="screen === 'answer'" class="reading">
        <button class="back" @click="home"><ArrowLeft aria-hidden="true" />{{ t("app.backToField") }}</button>
        <div class="eyeline">{{ t("app.question") }}</div>
        <h1>{{ question }}</h1>
        <button v-if="spokenAsked && spokenAsked.heard === question && !busy" class="control" @click="keepAsVocal">
          {{ t("app.keepAsVoice") }}
        </button>
        <p v-if="answer?.understood" class="quiet">{{ t("app.understood", { q: answer.understood }) }}</p>
        <ThinkingIndicator v-if="busy" :label="busy" />
        <p class="visually-hidden" aria-live="polite">{{ answerSpoken }}</p>
        <section v-if="!answer && earlyHits.length" class="early-sources" :aria-label="t('app.foundSources')">
          <p v-if="earlyDraft" class="early-draft" aria-live="polite"><span class="eyeline">{{ t("app.earlyDraft") }}</span>{{ earlyDraft }}</p>
          <h2>{{ t("app.foundSources") }}</h2>
          <details v-for="hit in earlyHits" :key="hit.cid"><summary>{{hit.title}}<span v-if="hit.page"> · {{ t("common.page", { n: hit.page }) }}</span></summary><p>{{hit.text}}</p></details>
        </section>
        <template v-if="answer"
          ><template v-if="answer.mode === 'missing' || answer.mode === 'extracts'">
            <template v-if="answer.written">
              <div class="eyeline answer-origin">{{ writtenLabels[answer.written.kind] }}</div>
              <div class="response">
                <p v-for="(l, i) in answer.written.lines" :key="i">
                  {{ l.text }}
                  <button v-if="l.index !== null" class="cite" :aria-label="t('app.openSource', { n: l.index + 1 })" @click="showSource(answer.hits[l.index], $event)">{{ l.index + 1 }}</button>
                </p>
              </div>
            </template>
            <div v-else class="response"><p>{{ serverText(answer.summary ?? "") }}</p></div>
          </template>
          <section v-if="answer.mode === 'calcul' && answer.calc" class="calculation">
            <div class="eyeline answer-origin">{{ t("app.calcOrigin") }}</div>
            <p class="equation">{{ t("app.calcResult", { n: amount(answer.calc.result) }) }}
              <template v-for="i in [...new Set(answer.calc.terms.map(term => term.index))]" :key="String(i)"><button v-if="i !== null" class="cite" :aria-label="t('app.openSource', { n: i + 1 })" @click="showSource(answer.hits[i], $event)">{{ i + 1 }}</button></template>
            </p>
            <details><summary>{{ t("app.checkCalc") }}</summary><p>{{ equation(answer) }}</p>
            <ul>
              <li v-for="(term, i) in answer.calc.terms" :key="i">
                <strong>{{ amount(term.value) }}</strong>
                <template v-if="term.index !== null">
                  <span>{{ t("common.quoted", { text: term.quote ?? "" }) }}</span>
                  <button class="cite" :aria-label="t('app.openSource', { n: term.index + 1 })" @click="showSource(answer.hits[term.index], $event)">{{ term.index + 1 }}</button>
                </template>
                <span v-else>{{ t("app.givenInQuestion") }}</span>
              </li>
            </ul></details>
          </section>
          <div v-if="answer.mode === 'answer'" class="eyeline answer-origin">{{ t("app.answerOrigin") }}</div>
          <div v-if="answer.mode === 'answer'" class="response">
            <p
              v-for="(l, i) in answer.lines"
              :key="i"
              :class="{ unverified: !l.verified }"
            >
              {{ l.text }}
              <button
                v-if="l.index !== null"
                class="cite"
                @click="showSource(answer.hits[l.index], $event, l.verified ? (l.quote ?? l.text) : undefined)"
                :aria-label="t('app.openSource', { n: l.index + 1 })"
              >
                {{ l.index + 1 }}</button
              ><small v-if="!l.verified">{{ t("app.unverified") }}</small
              ><small v-else-if="l.verification === 'relecture'">{{ t("app.confirmedByReread") }}</small>
            </p>
          </div>
          <div v-if="answerReadout" class="answer-voice-bar">
            <button
              type="button"
              class="control"
              :class="{ 'is-speaking': speaking || synthesizing }"
              @click="readCurrentAnswer"
            >
              <Square v-if="speaking" :size="13" aria-hidden="true" />
              <Volume2 v-else :size="14" aria-hidden="true" />
              {{
                synthesizing
                  ? t("app.voicePreparing")
                  : speaking
                    ? t("app.stopListening")
                    : kokoroReady
                      ? t("app.listenAnswer")
                      : t("app.installVoice")
              }}
            </button>
            <button
              v-if="kokoroReady"
              type="button"
              class="control voice-toggle"
              :class="{ 'is-muted': voiceMuted }"
              :aria-pressed="voiceMuted"
              @click="toggleVoiceMute"
            >
              <VolumeX v-if="voiceMuted" :size="14" aria-hidden="true" />
              <Volume2 v-else :size="14" aria-hidden="true" />
              {{ voiceMuted ? t("app.unmuteVoice") : t("app.muteVoice") }}
            </button>
          </div>
          <p v-if="answer.coverage && (answer.coverage.waiting || answer.coverage.failed || answer.coverage.uncertain)" class="quiet">{{ t("app.coverage", { waiting: answer.coverage.waiting, failed: answer.coverage.failed, uncertain: answer.coverage.uncertain }) }}</p>
          <p v-if="answer.focusedSpace" class="quiet">{{ t("app.alsoChecked", { where: spaces.find(s => s.id === answer?.focusedSpace)?.path ?? t("app.topicSpace") }) }}</p>
          <p v-if="currentSpace?.sealed" class="quiet">{{ t("app.sealedNote", { path: currentSpace.path }) }}</p>
          <p v-if="!scope && answer.mode !== 'answer' && answer.mode !== 'calcul' && spaces.some(s => s.sealed)" class="sealed-notice">
            <Lock :size="14" aria-hidden="true" />{{ t("app.notSearchedSealed", { list: spaces.filter(s => s.sealed).map(s => s.path).join(' · ') }) }}
          </p>
          <details v-if="!scope && answer.mode !== 'answer' && answer.mode !== 'calcul'" class="scope-details">
            <summary>{{ t("app.whichSpaces") }}</summary>
            <p v-if="answer.diagnostic">{{ serverText(answer.diagnostic) }}</p>
            <p v-if="answer.hits.length">{{ t("app.shownExtracts", { list: [...new Set(answer.hits.map(h => spaces.find(s => s.id === h.space)?.path ?? t("app.noSpaceItems")))].join(' · ') }) }}</p>
            <p>{{ t("app.included") }}<span v-for="s in spaces.filter(s => !s.sealed)" :key="s.id"> · {{ s.path }}</span>.</p>
            <p v-if="spaces.some(s => s.sealed)">{{ t("app.excludedSealed", { list: spaces.filter(s => s.sealed).map(s => s.path).join(' · ') }) }}</p>
          </details>
          <p v-if="answer.pending" class="quiet">
            {{ t("app.notFullyIndexed") }}
          </p>
          <p v-if="answer.fallback" class="quiet">{{ serverText(answer.fallback) }}</p>
          <div v-if="answer.hits.length" v-fluid="{ items: 'button' }" class="shapes" role="group" :aria-label="t('app.seeAsVisual')">
            <span>{{ t("app.seeAs") }}</span>
            <button v-for="[kind, label, icon] in shapes" :key="kind" class="control" :disabled="!!busy" @click="runVisual(kind, answer.understood ?? question)">
              <component :is="icon" :size="14" aria-hidden="true" />{{ label }}
            </button>
          </div>
          <Feedback v-if="answered" :key="answered.id" v-bind="answered" :session="session" :answer="answer" />
          <button
            v-if="answer.mode !== 'answer' && answer.mode !== 'calcul' && answer.hits.length"
            class="control"
            :disabled="!!busy"
            :title="t('app.askOpinionTitle')"
            @click="runAssist('advice', answer.understood ?? question)"
          >
            <Lightbulb :size="14" aria-hidden="true" />{{ t("app.askOpinion") }}
          </button>
          <button
            class="control"
            v-if="(answer.mode === 'answer' || answer.mode === 'calcul') && answer.hits.length"
            @click="saveNotebook"
          >
            {{ t("app.saveNotebook") }}
          </button>
          <details v-if="answer.hits.length" class="scope-details" :key="question">
            <summary>{{ t("app.seePassages", { n: answer.hits.length }) }}</summary>
            <blockquote v-for="(h, i) in answer.hits" :key="h.cid">
              {{ h.text }}
              <button
                class="cite"
                :aria-label="t('app.openSource', { n: i + 1 })"
                @click="showSource(h, $event)"
              >
                {{ i + 1 }}
              </button>
              <footer>
                {{ h.title
                }}{{
                  h.page
                    ? " · " + t("common.page", { n: h.page })
                    : h.kind === "audio"
                      ? " · " + clock(h.start)
                      : ""
                }}{{ h.uncertain ? " · " + t("app.uncertainReading") : "" }}
              </footer>
            </blockquote></details
          ></template
        >
      </main>
      <VisualView
        v-else-if="screen === 'visual' && visualAsk"
        :ask="visualAsk"
        :visual="visual"
        :busy="busy"
        @back="home"
        @shape="(kind) => runVisual(kind, visualAsk!.request)"
        @source="(hit, event) => showSource(hit, event)"
      />
      <AssistView
        v-else-if="screen === 'assist' && task"
        :kind="task.kind"
        :request="task.request"
        :where="task.where"
        :draft="draft"
        :busy="busy"
        @back="home"
        @source="(hit, event) => showSource(hit, event)"
        @save="saveDraft"
        @install-voice="showSettings('modeles')"
      />
      <GraphView
        :key="scope"
        :space="scope"
        v-else-if="screen === 'graph'"
        :session="session"
        :items="items"
        :focus="graphFocus"
        @source="showDoc"
        @changed="renamedNote"
        @home="home"
        @leave="back"
      />
      <ReviewView
        :key="'review:' + scope"
        v-else-if="screen === 'review'"
        :session="session"
        :space="scope"
        :name="currentSpace?.path ?? t('app.wholeVault')"
        :isolated="!!currentSpace?.sealed"
        :revision="revision"
        :start="reviewStart"
        @entity="(id) => openGraph(id)"
        @source="showDoc"
        @changed="renamedNote"
        @home="home"
      />
      <Overview
        :key="'overview:' + scope"
        v-else-if="screen === 'overview'"
        :session="session"
        :space="scope"
        :name="currentSpace?.path ?? t('app.wholeVault')"
        :isolated="!!currentSpace?.sealed"
        :items="items"
        :revision="revision"
        @source="showDoc"
        @graph="openGraph()"
        @review="openReview()"
        @home="home"
      />
      <main v-else-if="screen === 'doc'" class="reading">
        <SourceView
          :id="documentId"
          :revision="revision"
          :cid="documentCid"
          :status="items.find((i) => i.id === documentId)?.status"
          :active="activeVoice === documentId"
          @changed="editedVoice"
          @export="exportItem"
          @citation="showDoc"
          :session="session"
          @close="back"
          @entity="showEntity"
          @retry="retry"
          @ask="(q, id) => submit('ask', q, id)"
          @models="showSettings('modeles')"
          @error="fail"
        >
          <template #actions>
            <SpacePicker
              :spaces="spaces"
              :model-value="items.find((i) => i.id === documentId)?.space ?? ''"
              @select="(target) => moveTo(documentId, target)"
            />
            <button
              class="control icon-only doc-delete"
              :aria-label="t('app.deleteItem')"
              :title="t('app.deleteItem')"
              @click="deleting = items.find((i) => i.id === documentId) ?? { id: documentId, title: t('app.thisItem'), kind: '', created: 0, status: 'ready', error: '' }"
            >
              <Trash2 :size="14" aria-hidden="true" />
            </button>
          </template>
        </SourceView>
      </main>
      <main v-else class="reading">
        <button class="back" @click="back"><ArrowLeft aria-hidden="true" />{{ t("common.back") }}</button>
        <div class="eyeline">{{ entityLabel(entity?.label ?? "NAME") }}</div>
        <h1>{{ entity?.name }}</h1>
        <button
          class="item-row"
          v-for="i in related"
          :key="i.id"
          @click="showDoc(i.id)"
        >
          <time>{{ day(i.created) }}</time
          ><span>{{ i.title }}</span>
        </button>
      </main>
      <div v-if="source" class="veil" @click.self="closeSource">
        <aside
          class="source-panel"
          role="dialog"
          aria-modal="true"
          :aria-label="t('app.citedSource')"
        >
          <SourceView
            :id="source.id"
            :revision="revision"
            :cid="source.cid" :claim="source.claim"
            :status="items.find((i) => i.id === source?.id)?.status"
            :active="activeVoice === source.id"
            @changed="editedVoice"
            @export="exportItem"
            @citation="
              (id, cid) => {
                source = undefined;
                showDoc(id, cid);
              }
            "
            :session="session"
            panel
            @close="closeSource"
            @entity="showEntity"
            @retry="retry"
            @ask="(q, id) => submit('ask', q, id)"
            @error="fail"
            @models="showSettings('modeles')"
          />
        </aside>
      </div>
      <Transition name="dialog">
      <div v-if="settings" class="veil centered" @click.self="settings = false">
        <Settings
          :path="path"
          :session="session"
          :initial="settingTab"
          @close="settings = false"
          @guide="replayGuide"
          @lock="lock"
          @reset="resetDone"
          @activity="
            watchAt = 0;
            schedule(10);
          "
          @error="fail"
        />
      </div>
      </Transition>
      <div v-if="menu" class="menu-layer" @click.self="menu = undefined">
        <div
          v-fluid="{ items: 'button' }"
          class="context-menu"
          role="menu"
          :style="{ left: menu.x + 'px', top: menu.y + 'px' }"
        >
          <button role="menuitem" @click="showDoc(menu.item.id)">{{ t("common.open") }}</button
          ><button role="menuitem" @click="exportItem(menu.item)">{{ t("app.exportPlain") }}</button
          ><button
            role="menuitem"
            @click="
              deleting = menu.item;
              menu = undefined;
            "
          >
            {{ t("common.deleteEllipsis") }}
          </button>
        </div>
      </div>
      <Transition name="dialog">
      <div v-if="dressed" class="veil centered" @click.self="dressing = ''">
        <section class="sheet confirm-sheet appearance-sheet" role="dialog" aria-modal="true" :aria-label="t('app.iconColor')">
          <h2>{{ t("app.appearanceOf", { name: dressed.name }) }}</h2>
          <AppearancePicker
            :key="dressed.id"
            :name="dressed.name"
            :color="spaceColor(dressed)"
            :custom="!!dressed.color"
            :icon="dressed.icon ?? ''"
            @color="setLook('space_color', { id: dressed.id, color: $event })"
            @icon="setLook('space_icon', { id: dressed.id, icon: $event })"
          />
          <button class="primary" autofocus @click="dressing = ''">{{ t("common.done") }}</button>
        </section>
      </div>
      </Transition>
      <Transition name="dialog">
      <div v-if="deleting" class="veil centered">
        <section
          class="sheet confirm-sheet"
          role="alertdialog"
          aria-modal="true"
          aria-labelledby="delete-item-title"
          aria-describedby="delete-item-text"
        >
          <h2 id="delete-item-title">{{ t("app.deleteItemTitle") }}</h2>
          <p id="delete-item-text">{{ t("app.deleteItemText", { title: deleting.title }) }}</p>
          <button autofocus @click="deleting = undefined">{{ t("common.cancel") }}</button
          ><button class="primary" @click="remove">{{ t("common.delete") }}</button>
        </section>
      </div>
      </Transition>
      <Transition name="dialog">
      <div v-if="doomed" class="veil centered">
        <section class="sheet confirm-sheet" role="alertdialog" aria-modal="true" aria-labelledby="delete-space-title">
          <h2 id="delete-space-title">{{ t("app.deleteSpaceTitle", { name: doomed.space.name }) }}</h2>
          <p v-if="doomed.items || doomed.folders">{{ t("app.deleteSpaceContents", { items: doomed.items, folders: doomed.folders }) }}</p>
          <p v-else>{{ t("app.spaceEmpty") }}</p>
          <p v-if="doomed.leaks && (doomed.items || doomed.folders)"><strong>{{ t("app.deleteSpaceLeaks") }}</strong></p>
          <p v-if="doomed.notes">{{ t("app.deleteSpaceNotes") }}</p>
          <p v-if="doomed.items" class="secondary">{{ t("app.backupsKeepCopy") }}</p>
          <button autofocus @click="doomed = undefined">{{ t("common.cancel") }}</button>
          <template v-if="doomed.items || doomed.folders">
            <button @click="deleteSpace(false)">{{ t("app.deleteAll") }}</button>
            <button class="primary" @click="deleteSpace(true)">{{ t("app.keepContents") }}</button>
          </template>
          <button v-else class="primary" @click="deleteSpace(false)">{{ t("common.delete") }}</button>
        </section>
      </div>
      </Transition>
      <Transition name="dialog">
      <div v-if="asking" class="veil centered">
        <section class="sheet confirm-sheet" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title" aria-describedby="confirm-text">
          <h2 id="confirm-title">{{ t("common.confirm") }}</h2>
          <p id="confirm-text">{{ serverText(asking.message) }}</p>
          <button autofocus @click="asking = undefined">{{ t("common.cancel") }}</button
          ><button class="primary" @click="acceptAsk">{{ t("common.continue") }}</button>
        </section>
      </div>
      </Transition>
      <Onboarding
        v-if="guide"
        :session="session"
        :items="items"
        :answered="guideAnswers"
        :last-answer="guideAnswer"
        @close="closeGuide"
        @pick="pick(false)"
        @note="(note) => submit('note', note)"
        @ask="(q) => submit('ask', q)"
      />
      <div v-if="dragging" class="drop-target">
        {{ t("app.dropInto", { where: currentSpace?.path ?? t('app.wholeVault') }) }}
      </div></template
    >
    </div>
    <footer v-if="session && !phrase" ref="dock" class="dock" :aria-label="t('app.homeTitle')">
      <div class="dock-inner">
        <div class="composer" :class="{ recording }">
          <HorizonField ref="horizon" />
          <textarea
            ref="field"
            v-model="text"
            rows="1"
            :aria-label="t('app.homeTitle')"
            :title="t('app.fieldTitle')"
            :placeholder="
              recording
                ? t('app.recordingPlaceholder', { time: clock(recordSeconds) })
                : t('app.fieldPlaceholder')
            "
            @keydown.enter.exact.prevent="submit()"
            @keydown.enter.ctrl.prevent="submit('ask')"
            @keydown.enter.meta.prevent="submit('ask')"
            @focus="warmUp"
            @input="
              warmUp();
              mode = null;
              lastEntry = '';
            "
          ></textarea>
          <div class="voice-buttons">
            <button v-if="!recording" class="mic" :title="t('app.recordVoice')" @click="mic">
              <Mic :size="15" aria-hidden="true" /><span>{{ t("app.voice") }}</span>
            </button>
            <button v-else class="mic" :title="t('app.stopVoice')" @click="endRecording">
              <Square :size="14" fill="currentColor" aria-hidden="true" /><span>{{ t("app.stop") }}</span>
            </button>
          </div>
        </div>
        <div v-fluid="{ items: 'button' }" class="composer-foot">
          <template v-if="text.trim()"
            ><button @click="submit()">
              {{ drawing ? t("app.prepareVisual") : preparing ? t("app.prepareAI") : isQuestion ? t("app.askQuestion") : t("app.saveNote") }}
              <span aria-hidden="true">↵</span></button
            ><button @click="mode = drawing || preparing || isQuestion ? 'note' : 'ask'">
              {{ drawing || preparing || isQuestion ? t("app.dropInstead") : t("app.askInstead") }}
            </button></template
          >
          <template v-else
            ><button @click="pick()">
              <Paperclip :size="14" aria-hidden="true" />{{ t("app.dropFile") }}</button
            ><span aria-hidden="true">·</span
            ><button @click="pick(true)">
              <FolderOpen :size="14" aria-hidden="true" />{{ t("app.importFolder") }}
            </button></template
          >
        </div>
        <div v-if="lastEntry" class="quiet">
          {{ t("app.noteSaved") }} <button @click="askInstead">{{ t("app.askInsteadQ") }}</button>
        </div>
        <NameFixes v-if="lastEntry && lastNoteId" :key="lastNoteId" :id="lastNoteId" :session="session" :version="lastEntry" @changed="renamedNote" />
      </div>
    </footer>
    <div
      v-if="error || notice || (busy && screen === 'home' && session)"
      class="feedback"
      :role="error ? 'alert' : 'status'"
    >
      {{ error || notice || busy }}
      <button
        v-if="error || notice"
        :aria-label="t('app.hideMessage')"
        @click="
          error = '';
          notice = '';
        "
      >
        {{ t("common.close") }}
      </button>
    </div>
  </div>
</template>
