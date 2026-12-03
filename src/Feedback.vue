<script setup lang="ts">
import { nextTick, ref } from "vue";
import { ThumbsUp, ThumbsDown } from "@lucide/vue";
import { call, type Answer } from "./api";
import { t, errorText } from "./i18n";

const props = defineProps<{
  session: string;
  space: string;
  id: string;
  question: string;
  previous?: { question: string; answer: string };
  answer: Answer;
}>();
// Les mêmes libellés que feedback.rs : un motif inconnu y est ignoré.
const choices = ["faux", "hors-sujet", "incomplet", "pas trouvé alors que c’est là", "mauvaise source"];
const reasonKeys = ["feedback.wrong", "feedback.offTopic", "feedback.incomplete", "feedback.missed", "feedback.badSource"] as const;
const reasonName = (c: string) => t(reasonKeys[choices.indexOf(c)] ?? "feedback.wrong");
const rating = ref<"up" | "down">(),
  reasons = ref<string[]>([]),
  expected = ref(""),
  open = ref(false),
  saving = ref(false),
  status = ref(""),
  form = ref<HTMLFormElement>();
// La barre de saisie couvre le bas de l’écran : le formulaire est amené au milieu.
async function show() {
  open.value = true;
  await nextTick();
  form.value?.scrollIntoView({ block: "center" });
}

async function save(next: "up" | "down" | undefined, done: string) {
  saving.value = true;
  try {
    await call("feedback_save", {
      session: props.session,
      space: props.space || null,
      id: props.id,
      rating: next ?? null,
      reasons: next === "down" ? reasons.value : [],
      expected: next === "down" ? expected.value : "",
      question: props.question,
      previous: props.previous ?? null,
      answer: props.answer,
    });
    rating.value = next;
    status.value = done;
    return true;
  } catch (e) {
    status.value = errorText(e);
    return false;
  } finally {
    saving.value = false;
  }
}
// Recliquer sur le même pouce retire le retour.
async function rate(choice: "up" | "down") {
  const next = rating.value === choice ? undefined : choice;
  if (await save(next, next ? t("feedback.kept") : t("feedback.removed")))
    next === "down" ? await show() : (open.value = false);
}
async function detail() {
  if (await save("down", t("feedback.thanks"))) open.value = false;
}
</script>
<template>
  <section class="rating" :aria-label="t('feedback.title')">
    <div class="rating-row">
      <button class="control" :aria-pressed="rating === 'up'" :disabled="saving" :aria-label="t('feedback.good')" :title="t('feedback.good')" @click="rate('up')">
        <ThumbsUp :size="15" aria-hidden="true" />
      </button>
      <button class="control" :aria-pressed="rating === 'down'" :disabled="saving" :aria-label="t('feedback.bad')" :title="t('feedback.bad')" @click="rate('down')">
        <ThumbsDown :size="15" aria-hidden="true" />
      </button>
      <button v-if="rating === 'down' && !open" class="small-link" @click="show">{{ t("feedback.editFix") }}</button>
      <span class="quiet" role="status">{{ status }}</span>
    </div>
    <form v-if="open" ref="form" @submit.prevent="detail">
      <fieldset>
        <legend>{{ t("feedback.whatsWrong") }}</legend>
        <label v-for="c in choices" :key="c"><input v-model="reasons" type="checkbox" :value="c" />{{ reasonName(c) }}</label>
      </fieldset>
      <label class="rating-expected">{{ t("feedback.expected") }}<textarea v-model="expected" rows="3" maxlength="4000" /></label>
      <button class="control" :disabled="saving">{{ t("feedback.saveFix") }}</button>
    </form>
  </section>
</template>
