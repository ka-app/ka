<script setup lang="ts">
import { ref, watch } from "vue";
import { call } from "./api";
import { t, errorText } from "./i18n";

// `version` change quand le texte du document change : les propositions sont alors relues.
const props = defineProps<{ session: string; id: string; version: string }>();
const emit = defineEmits<{ changed: [] }>();
interface Pair { heard: string; canonical: string; kind?: "complet" | "orthographe" }
const suggestions = ref<Pair[]>([]),
  fixes = ref<Pair[]>([]),
  saving = ref(false),
  status = ref("");

function show(out: { suggestions: Pair[]; fixes: Pair[] }) {
  suggestions.value = out.suggestions;
  fixes.value = out.fixes;
}
watch(() => [props.id, props.version], async ([id]) => {
  try {
    const out = await call<{ suggestions: Pair[]; fixes: Pair[] }>("name_suggestions", { session: props.session, id: props.id });
    if (id === props.id) show(out);
  } catch {
    show({ suggestions: [], fixes: [] });
  }
}, { immediate: true });

async function act(op: "name_decide" | "name_undo", pair: Pair, accept: boolean) {
  saving.value = true;
  status.value = "";
  try {
    show(await call(op, { session: props.session, id: props.id, heard: pair.heard, canonical: pair.canonical, accept }));
    if (op === "name_decide" && !accept) status.value = t("ui.nameNoted");
    else emit("changed");
  } catch (e) {
    status.value = errorText(e);
  } finally {
    saving.value = false;
  }
}
</script>
<template>
  <section v-if="suggestions.length || fixes.length || status" class="name-fixes" :aria-label="t('ui.namesToCheck')">
    <p v-for="f in fixes" :key="'fait-' + f.heard">
      <span>{{ t("ui.fixedAsBefore", { heard: f.heard, canonical: f.canonical }) }}</span>
      <button class="control" :disabled="saving" @click="act('name_undo', f, false)">{{ t("common.cancel") }}</button>
    </p>
    <p v-for="s in suggestions" :key="s.heard + s.canonical">
      <span>{{ t("ui.isItBefore", { heard: s.heard }) }}<strong>{{ s.canonical }}</strong>{{ t("ui.isItAfter") }}</span>
      <button class="control" :disabled="saving" :aria-label="t('ui.yesReplace', { heard: s.heard, canonical: s.canonical })" @click="act('name_decide', s, true)">{{ t("ui.yes") }}</button>
      <button class="control" :disabled="saving" :aria-label="t('ui.noNot', { heard: s.heard, canonical: s.canonical })" @click="act('name_decide', s, false)">{{ t("ui.no") }}</button>
    </p>
    <span v-show="status" class="name-status" role="status">{{ status }}</span>
  </section>
</template>
