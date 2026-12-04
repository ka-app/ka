<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import DocumentExtract from "./DocumentExtract.vue";
import VoiceActivity from "./VoiceActivity.vue";
import AudioPlayer from "./AudioPlayer.vue";
import NoteEditor from "./NoteEditor.vue";
import VoiceEditor from "./VoiceEditor.vue";
import NameFixes from "./NameFixes.vue";
import { ArrowLeft } from "@lucide/vue";
import { blobUrl, call, day, kindLabel, type Doc, type Entity } from "./api";
import { t, errorText, serverText } from "./i18n";
const props = defineProps<{
  id: string;
  cid?: number;
  session: string;
  panel?: boolean;
  claim?: string;
  status?: string;
  revision?: number;
  active?: boolean;
}>();
const emit = defineEmits<{
  close: [];
  entity: [Entity];
  error: [string];
  retry: [string];
  models: [];
  citation: [string, number];
  changed: [];
  export: [Doc];
  ask: [string, string];
}>();
const doc = ref<Doc>(),
  file = ref(""),
  page = ref(1),
  pages = ref(1),
  loading = ref(true),
  imageBusy = ref(false),
  issue = ref("");
const body = ref<HTMLElement>();
let epoch = 0,
  frame = 0;
const selected = computed(() =>
  doc.value?.passages.find((p) => p.cid === props.cid),
);
const literal = computed(() => {
  const text=selected.value?.text, claim=props.claim?.trim().replace(/[.!?]+$/u,"");
  if(!text || !claim)return;
  const i=text.toLocaleLowerCase().indexOf(claim.toLocaleLowerCase());
  if(i>=0)return {start:i,end:i+claim.length,text:text.slice(i,i+claim.length)};
});
const rects = computed(() => {
  const passage=selected.value;
  if(!passage || (doc.value?.kind!=="image" && passage.page!==page.value)) return [];
  const boxes=passage.rects??[], span=literal.value;
  if(span && boxes.length && boxes.every(r=>r.length>=6))
    return boxes.filter(r=>r[4]<span.end && r[5]>span.start);
  return boxes;
});
function clearFile() {
  if (file.value.startsWith("blob:")) URL.revokeObjectURL(file.value);
  file.value = "";
}
async function renderPage() {
  const ver = ++frame;
  imageBusy.value = true;
  try {
    const r = await call<{ image: string; pages: number }>("render", {
      session: props.session,
      id: props.id,
      page: page.value,
    });
    if (ver !== frame) return;
    clearFile();
    file.value = blobUrl(r.image, "image/jpeg");
    pages.value = r.pages;
  } catch (e) {
    if (ver === frame) issue.value = errorText(e);
  } finally {
    if (ver === frame) imageBusy.value = false;
  }
}
async function load() {
  const ver = ++epoch;
  frame++;
  clearFile();
  loading.value = true;
  doc.value = undefined;
  issue.value = "";
  try {
    const d = await call<Doc>("document", {
      session: props.session,
      id: props.id,
    });
    if (ver !== epoch) return;
    doc.value = d;
    page.value = selected.value?.page || 1;
    pages.value = 1;
    if (d.kind === "pdf") await renderPage();
    if (d.kind === "image" || d.kind === "audio") {
      const data = await call<string>("raw", {
        session: props.session,
        id: d.id,
      });
      if (ver !== epoch) return;
      const ext = d.original.split(".").pop()?.toLowerCase() ?? "";
      const mime: Record<string, string> = {
        jpg: "image/jpeg",
        jpeg: "image/jpeg",
        png: "image/png",
        webp: "image/webp",
        bmp: "image/bmp",
        wav: "audio/wav",
        ogg: "audio/ogg",
        webm: "audio/webm",
        mp3: "audio/mpeg",
        m4a: "audio/mp4",
        mp4: "audio/mp4",
        flac: "audio/flac",
      };
      file.value = blobUrl(data, mime[ext] ?? "application/octet-stream");
    }
  } catch (e) {
    if (ver === epoch) issue.value = errorText(e);
  } finally {
    if (ver === epoch) {
      loading.value = false;
      await nextTick();
      body.value
        ?.querySelector(".quoted")
        ?.scrollIntoView({ block: "nearest" });
    }
  }
}
// Un nom remplacé change le texte : le document est relu et son éditeur repart de ce texte.
const renamed = ref(0);
async function reread() {
  const stamp = epoch;
  try {
    const result = await call<Doc>("document", { session: props.session, id: props.id });
    if (stamp !== epoch) return;
    doc.value = result;
    renamed.value++;
    emit("changed");
  } catch (e) {
    if (stamp === epoch) issue.value = errorText(e);
  }
}
function jump(p: number) {
  page.value = p;
  void renderPage();
}
watch(() => [props.id, props.cid, props.session], load, { immediate: true });
watch(
  () => [props.status, props.revision],
  async (next, old) => {
    if (!old || (next[0] === old[0] && doc.value?.kind !== "audio")) return;
    const stamp = epoch;
    try {
      const result = await call<Doc>("document", {
        session: props.session,
        id: props.id,
      });
      if (stamp === epoch) doc.value = result;
    } catch (err) {
      if (stamp === epoch) issue.value = errorText(err);
    }
  },
);
onBeforeUnmount(() => {
  epoch++;
  frame++;
  clearFile();
});
</script>
<template>
  <section
    class="document"
    ref="body"
    :class="{ panel }"
    :aria-label="t('source.label')"
  >
    <header class="doc-bar">
      <button class="back" @click="emit('close')">
        <ArrowLeft :size="14" aria-hidden="true" />{{ panel ? t("source.close") : t("common.back") }}
      </button>
      <div v-if="$slots.actions" class="doc-bar-actions">
        <slot name="actions" />
      </div>
    </header>
    <VoiceActivity
      v-if="(active || status === 'pending') && !doc && active"
      :active="!!active"
    />
    <p v-else-if="loading && !doc" class="secondary" role="status">
      {{ t("source.opening") }}
    </p>
    <template v-if="doc">
      <div class="eyeline">
        {{ kindLabel(doc.kind) }} <span aria-hidden="true">·</span> {{ day(doc.created) }}
      </div>
      <h2 v-if="doc.kind !== 'audio'">{{ doc.title }}</h2>
      <p v-if="doc.error" class="notice">
        {{ serverText(doc.error) }}
        <button v-if="doc.status === 'voice'" @click="emit('models')">
          {{ t("source.models") }}</button
        ><button v-if="doc.status === 'error'" @click="emit('retry', doc.id)">
          {{ t("common.retry") }}
        </button>
      </p>
      <div v-if="doc.kind === 'pdf'" class="page-nav" role="group" :aria-label="t('source.pages')">
        <button :disabled="page <= 1 || imageBusy" @click="jump(page - 1)">
          {{ t("source.previous") }}</button
        ><span aria-live="polite">{{ t("source.pageOf", { page, pages }) }}</span
        ><button :disabled="page >= pages || imageBusy" @click="jump(page + 1)">
          {{ t("source.next") }}
        </button>
      </div>
      <div
        v-if="file && (doc.kind === 'pdf' || doc.kind === 'image')"
        class="page-image"
      >
        <img :src="file" :alt="doc.title" /><i
          v-for="(r, i) in rects"
          :key="i"
          :style="{
            left: r[0] * 100 + '%',
            top: r[1] * 100 + '%',
            width: r[2] * 100 + '%',
            height: r[3] * 100 + '%',
          }"
          aria-hidden="true"
        ></i>
      </div>
      <NameFixes
        v-if="doc.kind === 'audio' || doc.kind === 'note'"
        :key="'noms:' + doc.id"
        :id="doc.id"
        :session="session"
        :version="doc.status + doc.passages.map((p) => p.text).join('\n')"
        @changed="reread"
      />
      <VoiceEditor
        v-if="doc.kind === 'audio'"
        :key="'vocal:' + renamed"
        :doc="doc"
        :session="session"
        @changed="
          (d) => {
            doc = d;
            emit('changed');
          }
        "
        @ask="(q, id) => emit('ask', q, id)"
        @retry="(id) => emit('retry', id)"
      >
        <AudioPlayer
          v-if="file"
          :key="file"
          :src="file"
          :start="doc.edited ? 0 : Math.max(0,(selected?.start ?? 0)-2)"
          :stop-at="!doc.edited && selected && selected.end > selected.start ? selected.end+1 : undefined"
          :end="doc.passages.at(-1)?.end ?? 0"
          :autoplay="!!selected && !doc.edited"
          @download="emit('export', doc)"
        />
        <blockquote v-if="selected" class="quoted"><small>{{ doc.edited ? t('source.editedTranscript') : t('source.citedSegment') }}</small><p><mark v-if="literal">{{literal.text}}</mark><template v-else>{{selected.text}}</template></p></blockquote>
        <VoiceActivity
          v-if="doc.status === 'pending' || active"
          :active="!!active"
        />
      </VoiceEditor>
      <NoteEditor
        v-else-if="doc.kind === 'note'"
        :key="doc.id + ':' + renamed"
        :doc="doc"
        :session="session"
        :cid="cid"
        :literal="literal?.text"
        @changed="
          (d) => {
            doc = d;
            emit('changed');
          }
        "
        @citation="(id, c) => emit('citation', id, c)"
        @export="emit('export', doc)"
      />
      <DocumentExtract v-else :literal="literal?.text" :doc="doc" :page="page" :cid="cid" :session="session" @changed="(d)=>{doc=d;emit('changed')}" />
      <DocumentExtract v-if="doc.kind === 'note'" :key="'classer:' + doc.id" :doc="doc" :page="page" :session="session" @changed="(d)=>{doc=d;emit('changed')}" />
    </template>
    <p v-if="issue" class="notice" role="alert">{{ issue }}</p>
  </section>
</template>
