<script setup lang="ts">
import { ref, computed } from "vue";
import { Sparkles } from "@lucide/vue";
import { call, type Doc } from "./api";
import { t, errorText } from "./i18n";
import StructurePanel from "./StructurePanel.vue";
const props = defineProps<{ doc: Doc; session: string; cid?: number; literal?: string }>();
const emit = defineEmits<{
  changed: [Doc];
  citation: [string, number];
  export: [];
}>();
const structure = ref<InstanceType<typeof StructurePanel>>();
const editing = ref(false),
  title = ref(""),
  body = ref(""),
  base = ref(""),
  baseTitle = ref(""),
  busy = ref(false),
  error = ref("");
const lines = computed(() => (props.doc.body ?? "").split("\n"));
const refs = computed(
  () => new Map((props.doc.refs ?? []).map((r) => [String(r.n), r])),
);
const proof = (token: string) => refs.value.get(token.slice(1, -1));
function begin() {
  base.value = body.value = props.doc.body ?? "";
  baseTitle.value = title.value = props.doc.title;
  editing.value = true;
}
async function save(text: string, name: string, old: string, oldTitle: string) {
  busy.value = true;
  error.value = "";
  try {
    emit(
      "changed",
      await call<Doc>("note_edit", {
        session: props.session,
        id: props.doc.id,
        title: name,
        body: text,
        base: old,
        baseTitle: oldTitle,
      }),
    );
    editing.value = false;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
function toggle(i: number) {
  const text = [...lines.value];
  text[i] = text[i].replace(/^- \[([ xX])\]/, (_, x) =>
    x === " " ? "- [x]" : "- [ ]",
  );
  void save(
    text.join("\n"),
    props.doc.title,
    props.doc.body ?? "",
    props.doc.title,
  );
}
function jump(token: string) {
  const r = proof(token);
  if (r?.source && r.cid) emit("citation", r.source, r.cid);
}
</script>
<template>
  <section class="note-editor">
    <form v-if="editing" @submit.prevent="save(body, title, base, baseTitle)">
      <label>{{ t("note.title") }}<input v-model="title" required maxlength="160" /></label
      ><label
        >{{ t("note.body") }}<textarea v-model="body" required rows="9" /></label
      ><button class="control" :disabled="busy">{{ t("common.save") }}</button>
      <button type="button" @click="editing = false">{{ t("common.cancel") }}</button>
    </form>
    <template v-else
      ><div class="note-actions">
        <button class="control" @click="begin">{{ t("note.edit") }}</button
        ><button
          v-if="doc.body?.trim()"
          class="control"
          :disabled="busy || structure?.running"
          @click="structure?.run()"
        >
          <Sparkles :size="14" aria-hidden="true" />{{ structure?.running ? t("voice.structuring") : t("voice.structureAI") }}</button
        ><button class="control" @click="emit('export')">
          {{ t("note.exportMarkdown") }}
        </button>
      </div>
      <StructurePanel ref="structure" :doc="doc" :session="session" kind="note" @changed="emit('changed', $event)" />
      <div v-if="cid" class="passages">
        <p class="quoted">
          <mark v-if="literal">{{ literal }}</mark>
          <template v-else>{{ doc.passages.find((p) => p.cid === cid)?.text }}</template>
        </p>
      </div>
      <div v-for="(line, i) in lines" :key="i" class="note-line">
        <input
          v-if="/^- \[[ xX]\]/.test(line)"
          type="checkbox"
          :checked="line.charAt(3).toLowerCase() === 'x'"
          :disabled="busy"
          :aria-label="line.slice(6)"
          @change="toggle(i)"
        /><template
          v-for="(part, j) in line
            .replace(/^- \[[ xX]\] /, '')
            .split(/(\[\d+\])/)"
          :key="j"
          ><button
            v-if="proof(part)"
            class="note-ref"
            :disabled="!proof(part)?.cid"
            :title="
              proof(part)?.cid
                ? (proof(part)?.title ?? '')
                : t('note.recheckTitle')
            "
            :aria-label="proof(part)?.cid ? t('app.openSource', { n: part.slice(1, -1) }) : t('note.recheckTitle')"
            @click="jump(part)"
          >
            {{ part }}<small v-if="!proof(part)?.cid"> · {{ t("note.recheck") }}</small></button
          ><template v-else>{{ part }}</template></template
        >
      </div></template
    >
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>
