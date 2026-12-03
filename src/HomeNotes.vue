<script setup lang="ts">
// Le bloc-notes de l'espace : le même texte que « Mes notes » de l'Aperçu. L'IA ne le modifie jamais.
import { onBeforeUnmount, ref, watch } from "vue";
import { call } from "./api";
import { t, errorText } from "./i18n";

const props = defineProps<{ session: string; space: string }>();
const text = ref(""),
  saved = ref(""),
  state = ref(""),
  ready = ref(false);
const target = { session: props.session, space: props.space || null };
let timer: ReturnType<typeof setTimeout> | undefined,
  writing: Promise<void> = Promise.resolve();

async function load() {
  try {
    const page = await call<{ notes: string }>("page", target);
    text.value = saved.value = page.notes;
    ready.value = true;
  } catch (e) {
    state.value = errorText(e);
  }
}
void load();
// Les écritures se suivent : chacune part du texte réellement enregistré.
function save() {
  clearTimeout(timer);
  writing = writing.then(async () => {
    const value = text.value;
    if (!ready.value || value === saved.value) return;
    try {
      await call("page_notes", { ...target, notes: value, base: saved.value });
      saved.value = value;
      state.value = t("notes.saved");
    } catch (e) {
      state.value = errorText(e);
    }
  });
}
watch(text, (value) => {
  if (value === saved.value) return;
  state.value = "…";
  clearTimeout(timer);
  timer = setTimeout(save, 700);
});
onBeforeUnmount(save);
</script>
<template>
  <section class="panel notes" aria-labelledby="home-notes-title">
    <header>
      <h2 id="home-notes-title">{{ t("notes.title") }}</h2>
      <small role="status">{{ state }}</small>
    </header>
    <textarea
      v-model="text"
      :disabled="!ready"
      maxlength="100000"
      :aria-label="t('notes.label')"
      :placeholder="t('notes.placeholder')"
      @blur="save"
    ></textarea>
  </section>
</template>
<style scoped>
textarea{flex:1;min-height:200px;max-height:none;width:100%;resize:none;background:transparent;color:inherit;border:0;border-radius:10px;padding:.15rem .1rem;font:inherit;font-size:.94rem;line-height:1.7}
textarea:focus-visible{outline:none}
.notes:focus-within{background:linear-gradient(180deg,light-dark(#ffffff,#ffffff0d),var(--veil-end) 100%)}
small{color:var(--muted);font-size:.74rem;overflow-wrap:anywhere}
</style>
