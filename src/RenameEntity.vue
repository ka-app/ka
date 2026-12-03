<script setup lang="ts">
// Renommer un nom partout, ou le fusionner avec un nom qui existe déjà.
import { computed, ref, watch } from "vue";
import { call } from "./api";
import type { People } from "./names";
import { t, errorText } from "./i18n";

const props = defineProps<{ session: string; space: string; name: string; kind: string; others: string[] }>();
const emit = defineEmits<{ renamed: [string] }>();
type Merged = { alias: string; spelled: string; canonical: string };
const wanted = ref(""),
  text = ref(true),
  effect = ref(""),
  status = ref(""),
  saving = ref(false),
  merged = ref<Merged[]>([]),
  last = ref<{ id: number; old: string; new: string; locked: boolean }>();
const api = <T,>(op: string, args: Record<string, unknown> = {}) =>
  call<T>(op, { session: props.session, space: props.space || null, ...args });
const fusion = computed(() => props.others.includes(wanted.value.trim()));
async function load() {
  try {
    const out = await api<People>("people");
    merged.value = out.merged;
    last.value = out.history.find((c) => c.action === "rename" && !c.locked);
  } catch (e) {
    status.value = errorText(e);
  }
}
watch(
  () => props.name,
  () => {
    wanted.value = "";
    effect.value = "";
    void load();
  },
  { immediate: true },
);
const here = computed(() => merged.value.filter((m) => m.canonical === props.name && m.spelled !== props.name));
watch([wanted, text], () => (effect.value = ""));

async function preview() {
  status.value = "";
  try {
    const p = await api<{ vocals: number; notes: number; places: number }>("people_preview", { old: props.name, new: wanted.value, kind: props.kind });
    effect.value = !text.value
      ? t("names.onlyGraph")
      : p.places
        ? t("names.rewrites", { places: p.places, vocals: p.vocals, notes: p.notes })
        : t("names.notInTexts");
  } catch (e) {
    status.value = errorText(e);
  }
}
async function run(work: () => Promise<unknown>, done: string, next: string) {
  saving.value = true;
  try {
    await work();
    status.value = done;
    effect.value = "";
    emit("renamed", next);
    await load();
  } catch (e) {
    status.value = errorText(e);
  } finally {
    saving.value = false;
  }
}
function apply() {
  const next = wanted.value.trim();
  void run(() => api("people_rename", { old: props.name, new: next, kind: props.kind, text: text.value }), t("names.done", { old: props.name, new: next }), next);
}
const undo = () => run(() => api("people_undo", { entry: last.value!.id }), t("names.undone"), last.value?.old ?? props.name);
const separate = (m: Merged) => run(() => api("people_separate", { alias: m.alias }), t("names.separated", { name: m.spelled }), props.name);
</script>
<template>
  <section class="rename" :aria-label="t('names.renameOrMerge')">
    <form @submit.prevent="preview">
      <label>{{ t("names.renameOrMergeName", { name }) }}
        <input v-model="wanted" :list="'noms-' + kind" maxlength="160" :placeholder="t('names.newNamePlaceholder')" />
      </label>
      <datalist :id="'noms-' + kind"><option v-for="o in others" :key="o" :value="o" /></datalist>
      <label class="choice"><input v-model="text" type="checkbox" />{{ t("names.fixTextAlso") }}</label>
      <button class="control" :disabled="saving || !wanted.trim()">{{ t("names.preview") }}</button>
    </form>
    <div v-if="effect" class="confirm">
      <p>{{ fusion ? t("names.mergeWith", { name: wanted.trim() }) : t("names.newName", { name: wanted.trim() }) }} {{ effect }}</p>
      <button class="control" :disabled="saving" @click="apply">{{ fusion ? t("names.merge") : t("names.renameEverywhere") }}</button>
    </div>
    <p v-if="status" role="status">{{ status }}</p>
    <button v-if="last" class="control" :disabled="saving" @click="undo">{{ t("names.undoRename", { old: last.old, new: last.new }) }}</button>
    <p v-for="m in here" :key="m.alias" class="merged">
      <span>{{ t("names.mergedWith", { name: m.spelled }) }}</span>
      <button class="control" :disabled="saving" @click="separate(m)">{{ t("names.separate") }}</button>
    </p>
  </section>
</template>
<style scoped>
.rename{display:grid;gap:.6rem;justify-items:start;margin:.4rem 0 1rem;padding:.9rem 1rem;border:1px solid var(--line);border-radius:12px;font-size:.9rem}
.rename form{display:grid;gap:.6rem;justify-items:start;width:100%}
.rename form>label:first-child{display:grid;gap:.35rem;width:100%}
.rename input:not([type="checkbox"]){background:light-dark(#ffffff, #171717);border:1px solid var(--line);border-radius:8px;padding:.5rem;color:inherit;width:100%}
.choice,.merged{display:flex;gap:.5rem;align-items:center;color:var(--muted)}
.rename p{margin:0}
</style>
