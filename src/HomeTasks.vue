<script lang="ts">
// Les propositions de l'IA restent là quand on change d'écran, par session et par espace, jusqu'au verrouillage.
type Proposal = { text: string; source?: string; quote?: string; checked: boolean };
const kept = new Map<string, Proposal[]>();
</script>
<script setup lang="ts">
// Deux cases de l'accueil sur les mêmes tâches : « Rappels » (avec une date, sur un calendrier)
// et « À faire » (sans date). Donner ou retirer une date fait passer la tâche de l'une à l'autre.
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { ArrowUpRight, Check, Plus, Sparkles, Trash2, X } from "@lucide/vue";
import { call, type Assist } from "./api";
import DatePick from "./DatePick.vue";
import FluidScroll from "./FluidScroll.vue";
import MiniCalendar from "./MiniCalendar.vue";
import PriorityMenu from "./PriorityMenu.vue";
import ThinkingIndicator from "./ThinkingIndicator.vue";
import { longDay, shortDay } from "./dates";
import { horizon, sortReminders, sortTodos, type Level } from "./taskOrder";
import { horizonName, levelName } from "./taskLabels";
import { t, errorText, intlLocale } from "./i18n";

type Task = { id: string; text: string; due: string; state: "open" | "done"; origin: "user" | "ia"; source: string | null; priority: Level };
/** `sealed` : un espace isolé ne parle pas de ce qui est ailleurs. */
const props = defineProps<{ session: string; space: string; revision: number; sealed: boolean }>();
const emit = defineEmits<{ source: [string]; everything: [] }>();
const key = props.session + "|" + props.space;
const tasks = ref<Task[]>([]),
  fromTexts = ref<Proposal[]>([]),
  fromAi = ref<Proposal[]>(kept.get(key) ?? []),
  known = ref<string[]>([]),
  elsewhere = ref(0),
  todo = ref(""),
  reminder = ref(""),
  chosen = ref(""),
  hour = ref(""),
  todoLevel = ref<Level>(""),
  reminderLevel = ref<Level>(""),
  editing = ref<{ id: string; text: string; day: string; hour: string; priority: Level }>(),
  thinking = ref(false),
  issue = ref(""),
  note = ref(""),
  clock = ref(new Date());
const tick = setInterval(() => (clock.value = new Date()), 30000);
let version = 0,
  alive = true;
onBeforeUnmount(() => {
  clearInterval(tick);
  alive = false;
});
const api = <T,>(op: string, args: Record<string, unknown> = {}) =>
  call<T>(op, { session: props.session, space: props.space || null, ...args });

async function load() {
  const stamp = ++version;
  try {
    const out = await api<{ tasks: Task[]; suggested: Proposal[]; known: string[] }>("tasks");
    if (stamp !== version) return;
    tasks.value = out.tasks;
    fromTexts.value = out.suggested;
    known.value = out.known;
    // Un rappel appartient à son espace : sans ce mot, ceux notés ailleurs semblent avoir disparu.
    if (props.space && !props.sealed) {
      const all = await call<{ tasks: Task[] }>("tasks", { session: props.session, space: null });
      if (stamp !== version) return;
      const here = new Set(out.tasks.map((task) => task.id));
      elsewhere.value = all.tasks.filter((task) => task.due && task.state === "open" && !here.has(task.id)).length;
    }
  } catch (e) {
    if (stamp === version) issue.value = errorText(e);
  }
}
watch(() => [props.session, props.space, props.revision], load, { immediate: true });

// La même normalisation que tasks.rs : une proposition déjà acceptée ou refusée ne revient pas.
const same = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean).join(" ");
const proposals = computed(() => {
  const seen = new Set(known.value);
  return [...fromAi.value, ...fromTexts.value].filter((p) => !seen.has(same(p.text)) && seen.add(same(p.text)));
});

const pad = (n: number) => String(n).padStart(2, "0");
const today = computed(() => `${clock.value.getFullYear()}-${pad(clock.value.getMonth() + 1)}-${pad(clock.value.getDate())}`);
const nowStamp = computed(() => `${today.value}T${pad(clock.value.getHours())}:${pad(clock.value.getMinutes())}`);
const isLate = (due: string) => (due.includes("T") ? due <= nowStamp.value : due < today.value);
function when(due: string): { label: string; tone: "late" | "today" | "later" } {
  const [date, time] = due.split("T");
  const late = isLate(due);
  const named = date === today.value ? t("tasks.today") : shortDay(date);
  const label = time ? t("tasks.atTime", { day: named, time: clockTime(time) }) : named;
  return { label: late ? t("tasks.late", { label }) : label, tone: late ? "late" : date === today.value ? "today" : "later" };
}
const joined = (d: string, h: string) => (d ? (h ? `${d}T${h}` : d) : "");
/** « 14 h 30 » en français, « 2:30 PM » en anglais. */
const clockTime = (time: string) => {
  const [h, m] = time.split(":").map(Number);
  return new Date(2000, 0, 1, h, m).toLocaleTimeString(intlLocale.value, { hour: "numeric", minute: "2-digit" }).replace(/^(\d+):(\d+)$/, intlLocale.value.startsWith("fr") ? "$1 h $2" : "$1:$2");
};

// L'ordre d'affichage est dans taskOrder.ts.
const dated = computed(() => tasks.value.filter((task) => task.due));
const undated = computed(() => tasks.value.filter((task) => !task.due));
const marks = computed(() => {
  const days = new Map<string, "late" | "due">();
  for (const task of dated.value)
    if (task.state === "open" && days.get(task.due.slice(0, 10)) !== "late") days.set(task.due.slice(0, 10), isLate(task.due) ? "late" : "due");
  return days;
});
const onDay = (task: Task) => !chosen.value || task.due.startsWith(chosen.value);
const dueNow = computed(
  () => dated.value.filter((task) => task.state === "open" && (task.due.includes("T") ? task.due <= nowStamp.value : task.due <= today.value)).length,
);
const target = computed(() => chosen.value || today.value);

const groups = computed(() => [
  {
    kind: "reminders" as const,
    title: t("tasks.reminders"),
    // Un jour choisi : tout est du même jour, l’importance puis l’heure suffisent.
    open: sortReminders(dated.value.filter((task) => task.state === "open" && onDay(task)), chosen.value || today.value),
    done: dated.value.filter((task) => task.state === "done" && onDay(task)),
  },
  {
    kind: "todos" as const,
    title: t("tasks.todos"),
    open: sortTodos(undated.value.filter((task) => task.state === "open")),
    done: undated.value.filter((task) => task.state === "done"),
  },
]);

/** Le titre du groupe, au-dessus de son premier rappel. */
function heading(list: Task[], i: number) {
  if (chosen.value) return "";
  const group = horizon(list[i].due, today.value);
  return i && horizon(list[i - 1].due, today.value) === group ? "" : horizonName(group);
}

async function run(work: () => Promise<unknown>) {
  issue.value = "";
  try {
    await work();
  } catch (e) {
    issue.value = errorText(e);
  }
  await load();
}
// Le champ ne se vide qu'une fois la tâche enregistrée.
function addTodo() {
  if (!todo.value.trim()) return;
  void run(async () => {
    await api("task_save", { text: todo.value, due: "", priority: todoLevel.value });
    todo.value = todoLevel.value = "";
  });
}
function addReminder() {
  if (!reminder.value.trim()) return;
  void run(async () => {
    await api("task_save", { text: reminder.value, due: joined(target.value, hour.value), priority: reminderLevel.value });
    reminder.value = hour.value = reminderLevel.value = "";
  });
}
const toggle = (task: Task) => run(() => api("task_save", { id: task.id, text: task.text, due: task.due, state: task.state === "open" ? "done" : "open" }));
const remove = (task: Task) => run(() => api("task_delete", { id: task.id }));
const setLevel = (task: Task, priority: Level) => run(() => api("task_save", { id: task.id, text: task.text, due: task.due, state: task.state, priority }));
function startEdit(task: Task) {
  const [d = "", h = ""] = task.due.split("T");
  editing.value = { id: task.id, text: task.text, day: d, hour: h, priority: task.priority };
}
function saveEdit() {
  const e = editing.value!;
  const state = tasks.value.find((task) => task.id === e.id)?.state ?? "open";
  void run(async () => {
    await api("task_save", { id: e.id, text: e.text, due: joined(e.day, e.hour), state, priority: e.priority });
    editing.value = undefined;
  });
}
function decide(p: Proposal, accept: boolean) {
  void run(() =>
    api("task_save", { text: p.text, state: accept ? "open" : "refused", origin: "ia", source: p.source ?? null, quote: p.quote ?? "" }),
  );
}
async function askAi() {
  thinking.value = true;
  issue.value = note.value = "";
  try {
    const out = await api<Assist>("assist", { kind: "todo", request: t("app.taskTodoRequest"), id: crypto.randomUUID() });
    const found = out.lines
      .filter((l) => l.text && !l.heading)
      .map((l) => {
        const hit = l.index === null || l.index === undefined ? undefined : out.hits[l.index];
        return { text: l.text!, source: hit?.id, quote: hit?.text.slice(0, 600), checked: l.status === "source" };
      });
    kept.set(key, found);
    if (!alive) return;
    fromAi.value = found;
    await load();
    note.value = t("tasks.aiRead", { n: out.read.documents }) + (proposals.value.length ? "" : " " + t("tasks.nothingNew"));
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    thinking.value = false;
  }
}
</script>
<template>
  <section v-for="group in groups" :key="group.kind" class="panel" :class="group.kind" :aria-label="group.title">
    <header>
      <h2>{{ group.title }}</h2>
      <span v-if="group.kind === 'reminders' && dueNow" class="badge" role="img" :aria-label="t('tasks.dueNow', { n: dueNow })" :title="t('tasks.dueNow', { n: dueNow })">{{ dueNow }}</span>
      <button v-if="group.kind === 'todos'" class="control" :disabled="thinking" @click="askAi">
        <Sparkles :size="13" aria-hidden="true" />{{ thinking ? t("tasks.aiReading") : t("tasks.suggestWithAI") }}
      </button>
    </header>

    <template v-if="group.kind === 'reminders'">
      <MiniCalendar v-model:day="chosen" :marks="marks" />
      <form @submit.prevent="addReminder">
        <input v-model="reminder" class="quick" maxlength="500" :placeholder="chosen ? t('tasks.newReminderOn', { day: shortDay(chosen) }) : t('tasks.newReminderToday')" :aria-label="t('tasks.newReminder')" />
        <div v-if="reminder || hour" class="when">
          <input v-model="hour" type="time" :aria-label="t('tasks.reminderTime')" />
          <PriorityMenu :level="reminderLevel" :label="t('tasks.newReminderPriority')" named @pick="reminderLevel = $event" />
          <button class="control" :disabled="!reminder.trim()"><Plus :size="13" aria-hidden="true" />{{ t("tasks.addOn", { day: shortDay(target) }) }}</button>
        </div>
      </form>
      <div class="list-head">
        <h3>{{ chosen ? longDay(chosen) : t("tasks.upcoming") }}</h3>
        <button v-if="chosen" class="link" @click="chosen = ''">{{ t("tasks.seeAll") }}</button>
      </div>
    </template>
    <form v-else @submit.prevent="addTodo">
      <input v-model="todo" class="quick" maxlength="500" :placeholder="t('tasks.addTaskPlaceholder')" :aria-label="t('tasks.newTask')" />
      <div v-if="todo" class="when">
        <PriorityMenu :level="todoLevel" :label="t('tasks.newTaskPriority')" named @pick="todoLevel = $event" />
        <button class="control" :disabled="!todo.trim()"><Plus :size="13" aria-hidden="true" />{{ t("tasks.add") }}</button>
      </div>
    </form>

    <template v-if="group.kind === 'todos'">
      <p v-if="note" class="hint" role="status">{{ note }}</p>
      <ThinkingIndicator v-if="thinking" :label="t('tasks.aiReadingItems')" />
    </template>
    <p v-if="issue && group.kind === 'todos'" class="notice" role="alert">{{ issue }}</p>

    <FluidScroll class="body">
      <div v-fluid="{ items: '.row' }" class="rows">
        <div v-if="group.kind === 'todos' && proposals.length" class="proposals">
          <h3>{{ t("tasks.proposed") }}</h3>
          <div v-for="p in proposals" :key="p.text" class="row proposal">
            <div class="main">
              <span>{{ p.text }}</span>
              <small>
                {{ p.checked ? t("tasks.foundInSource") : t("assist.badgeCheck") }}
                <button v-if="p.source" class="link" @click="emit('source', p.source)">{{ t("tasks.seeSource") }} <ArrowUpRight :size="11" aria-hidden="true" /></button>
              </small>
            </div>
            <button class="icon" :aria-label="t('tasks.acceptLabel', { text: p.text })" :title="t('tasks.acceptTitle')" @click="decide(p, true)"><Check :size="14" aria-hidden="true" /></button>
            <button class="icon" :aria-label="t('tasks.declineLabel', { text: p.text })" :title="t('tasks.declineTitle')" @click="decide(p, false)"><X :size="14" aria-hidden="true" /></button>
          </div>
        </div>
        <p v-if="!group.open.length && !(group.kind === 'todos' && proposals.length)" class="hint">
          {{ group.kind === "todos" ? t("tasks.nothingToDo") : chosen ? t("tasks.noReminderDay") : t("tasks.noReminder") }}
        </p>
        <template v-for="(task, i) in group.open" :key="task.id">
        <h4 v-if="group.kind === 'reminders' && heading(group.open, i)">{{ heading(group.open, i) }}</h4>
        <div class="row">
          <form v-if="editing?.id === task.id" class="edit" @submit.prevent="saveEdit">
            <input v-model="editing.text" maxlength="500" :aria-label="t('tasks.taskText')" />
            <div class="when">
              <DatePick v-model:day="editing.day" :empty="t('tasks.addDate')" :label="t('tasks.reminderDate')" />
              <input v-if="editing.day" v-model="editing.hour" type="time" :aria-label="t('tasks.time')" />
              <PriorityMenu :level="editing.priority" :label="t('tasks.taskPriority')" named @pick="editing.priority = $event" />
              <button class="control">{{ t("common.save") }}</button>
              <button type="button" class="control" @click="editing = undefined">{{ t("common.cancel") }}</button>
            </div>
          </form>
          <template v-else>
            <input type="checkbox" :aria-label="t('tasks.doneLabel', { text: task.text })" @change="toggle(task)" />
            <div class="main">
              <button class="text" :aria-description="t('tasks.clickToEdit')" @click="startEdit(task)">{{ task.text }}</button>
              <small v-if="task.due || task.source || task.priority">
                <span v-if="task.priority" class="level" :class="task.priority">{{ levelName(task.priority) }}</span>
                <span v-if="task.due" class="due" :class="when(task.due).tone">{{ when(task.due).label }}</span>
                <button v-if="task.source" class="link" @click="emit('source', task.source)">{{ t("tasks.source") }} <ArrowUpRight :size="11" aria-hidden="true" /></button>
              </small>
            </div>
            <PriorityMenu :level="task.priority" :label="t('tasks.priorityOf', { text: task.text })" @pick="setLevel(task, $event)" />
            <button class="icon quiet-icon" :aria-label="t('tasks.deleteLabel', { text: task.text })" :title="t('common.delete')" @click="remove(task)"><Trash2 :size="13" aria-hidden="true" /></button>
          </template>
        </div>
        </template>
        <p v-if="group.kind === 'reminders' && elsewhere && !chosen" class="hint elsewhere">
          {{ t("tasks.elsewhere", { n: elsewhere }) }}
          <button class="link" @click="emit('everything')">{{ t("tasks.seeInWholeVault") }}</button>
        </p>
        <details v-if="group.done.length">
          <summary>{{ t("tasks.doneCount", { n: group.done.length }) }}</summary>
          <div v-for="task in group.done" :key="task.id" class="row done">
            <input type="checkbox" checked :aria-label="t('tasks.reopenLabel', { text: task.text })" @change="toggle(task)" />
            <div class="main"><span>{{ task.text }}</span></div>
            <button class="icon quiet-icon" :aria-label="t('tasks.deleteLabel', { text: task.text })" :title="t('common.delete')" @click="remove(task)"><Trash2 :size="13" aria-hidden="true" /></button>
          </div>
        </details>
      </div>
    </FluidScroll>
  </section>
</template>
<style scoped>
form{display:grid;gap:6px}
.when{display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.when input{flex:1;min-width:6.5rem}
input:not([type="checkbox"]){background:var(--hover);color:inherit;border:1px solid transparent;border-radius:10px;padding:.5rem .7rem;font-size:.86rem;min-width:0}
input:not([type="checkbox"]):focus-visible{border-color:light-dark(#9a9aa2,#6a6a6a)}
.control{display:inline-flex;gap:.35rem;align-items:center;font-size:.78rem}
.list-head{display:flex;gap:10px;align-items:center;padding-top:8px;border-top:1px solid var(--hairline)}
.list-head h3{margin:0 auto 0 0;font-size:.8rem;color:var(--muted)}
.list-head h3::first-letter{text-transform:uppercase}
.row{display:flex;gap:.65rem;align-items:flex-start;padding:.5rem .45rem;border-radius:10px}
.row:focus-within{background:var(--hover)}
.rows{padding-right:12px}
.main{display:grid;gap:3px;flex:1;min-width:0;overflow-wrap:anywhere;font-size:.9rem;line-height:1.4}
.text{text-align:left;padding:0}
small{display:flex;gap:.6rem;align-items:center;flex-wrap:wrap;color:var(--muted);font-size:.74rem}
.link{display:inline-flex;gap:.15rem;align-items:center;padding:0;font-size:.76rem;color:var(--muted)}
.link:hover{text-decoration:underline}
.icon{display:grid;place-items:center;width:28px;height:28px;border-radius:8px;color:var(--muted)}
.icon:hover:not(:disabled){background:var(--hover)}
.quiet-icon{opacity:0;transition:opacity .15s}
.row:hover .quiet-icon,.row:focus-within .quiet-icon{opacity:1}
@media(hover:none){.quiet-icon{opacity:1}}
input[type="checkbox"]{appearance:none;flex:none;display:grid;place-items:center;width:17px;height:17px;margin:.12rem 0 0;border:1.5px solid light-dark(#9a9aa2,#6c6c6c);border-radius:50%;cursor:pointer}
input[type="checkbox"]:hover{border-color:var(--warm)}
input[type="checkbox"]:checked{background:var(--muted);border-color:var(--muted)}
input[type="checkbox"]:checked::after{content:"";width:4px;height:8px;margin-top:-2px;border:solid var(--bg);border-width:0 2px 2px 0;transform:rotate(45deg)}
input[type="checkbox"]:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.proposals{margin-bottom:.6rem;padding:.35rem .7rem .2rem;border-radius:12px;background:linear-gradient(180deg,color-mix(in srgb,var(--warm) 11%,transparent),color-mix(in srgb,var(--warm) 3%,transparent))}
.proposals h3{font-size:.76rem;font-weight:600;color:var(--warm);margin:.25rem 0}
.proposal:hover,.proposal:focus-within{background:transparent}
.due{color:var(--muted)}
h4{margin:.35rem 0 0;padding:0 .45rem;font-size:.72rem;font-weight:400;color:var(--muted)}
.level{font-weight:550}
.level.urgent{padding:.05rem .45rem;border-radius:6px;background:var(--warm);color:var(--on-warm)}
.level.high{color:var(--warm)}
.level.low{font-weight:400}
/* Le drapeau d’une tâche sans importance n’apparaît qu’au survol de sa ligne. */
.row :deep(.flag.none){opacity:0;transition:opacity .15s}
.row:hover :deep(.flag.none),.row:focus-within :deep(.flag.none),.row :deep(.flag.none[data-state="open"]){opacity:1}
@media(hover:none){.row :deep(.flag.none){opacity:1}}
.due.late{padding:.05rem .45rem;border-radius:6px;background:color-mix(in srgb,var(--warm) 15%,transparent);color:var(--warm);font-weight:550}
.due.today{color:var(--warm)}
.badge{min-width:20px;margin-right:auto;padding:0 6px;border-radius:10px;background:color-mix(in srgb,var(--warm) 18%,transparent);color:var(--warm);font-size:.72rem;font-weight:600;line-height:20px;text-align:center;order:0}
.done .main{text-decoration:line-through;color:var(--muted)}
.edit{flex:1}
details{margin-top:.5rem;font-size:.82rem;color:var(--muted)}
summary{cursor:pointer;padding:.25rem 0}
.hint{margin:.2rem 0;font-size:.82rem;color:var(--muted)}
.elsewhere{margin:.5rem .45rem}
.elsewhere .link{font-size:.82rem;text-decoration:underline}
</style>
