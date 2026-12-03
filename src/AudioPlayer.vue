<script setup lang="ts">
import { computed, ref } from "vue";
import { Play, Pause, Volume2, VolumeX, Download } from "@lucide/vue";
import { t } from "./i18n";
const props = defineProps<{
  src: string;
  start: number;
  autoplay: boolean;
  stopAt?: number;
  end: number;
}>();
const emit = defineEmits<{ download: [] }>();
const player = ref<HTMLAudioElement>(),
  playing = ref(false),
  muted = ref(false),
  clip = ref(true),
  elapsed = ref(0),
  length = ref(0),
  error = ref("");
const duration = computed(() => length.value || props.end || 0);
function time(seconds: number) {
  return Math.floor(seconds / 60) + ":" + String(Math.floor(seconds % 60)).padStart(2, "0");
}
function update() {
  const a = player.value;
  if (!a) return;
  if (clip.value && props.stopAt && !a.paused && a.currentTime >= props.stopAt) { a.pause(); clip.value=false; }
  elapsed.value = Number.isFinite(a.currentTime) ? a.currentTime : 0;
  if (Number.isFinite(a.duration)) length.value = a.duration;
  else if (a.seekable.length)
    length.value = a.seekable.end(a.seekable.length - 1);
}
async function toggle() {
  const a = player.value;
  if (!a) return;
  try {
    if (a.paused) await a.play();
    else a.pause();
  } catch {
    error.value = t("audio.unavailable");
  }
}
function loaded() {
  const a = player.value;
  if (!a) return;
  update();
  if (props.start > 0) a.currentTime = props.start;
  if (props.autoplay) void a.play().catch(() => {});
}
function seek(event: Event) {
  clip.value=false;
  if (player.value)
    player.value.currentTime = Number((event.target as HTMLInputElement).value);
}
</script>
<template>
  <div class="sound-player">
    <audio
      ref="player"
      :src="src"
      preload="metadata"
      :muted="muted"
      @loadedmetadata="loaded"
      @durationchange="update"
      @timeupdate="update"
      @playing="playing = true"
      @pause="playing = false"
      @ended="playing = false"
      @error="error = t('audio.unavailable')"
    />
    <button
      class="sound-play"
      :aria-label="playing ? t('audio.pause') : t('audio.play')"
      @click="toggle"
    >
      <Pause v-if="playing" aria-hidden="true" /><Play v-else aria-hidden="true" /></button
    ><span class="sound-time">{{ time(elapsed) }}</span>
    <input
      type="range"
      class="sound-seek"
      :aria-label="t('audio.position')"
      :aria-valuetext="time(elapsed)"
      :min="0"
      :max="duration || 1"
      step="0.1"
      :value="elapsed"
      :disabled="!duration"
      @input="seek"
    />
    <span class="sound-time">{{ duration ? time(duration) : "–:––" }}</span
    ><button
      class="sound-tool"
      :aria-label="muted ? t('audio.unmute') : t('audio.mute')"
      :aria-pressed="muted"
      @click="muted = !muted"
    >
      <VolumeX v-if="muted" aria-hidden="true" /><Volume2 v-else aria-hidden="true" /></button
    ><button
      class="sound-tool"
      :title="t('audio.download')"
      :aria-label="t('audio.download')"
      @click="emit('download')"
    >
      <Download aria-hidden="true" />
    </button>
  </div>
  <p v-if="error" class="notice" role="alert">{{ error }}</p>
</template>
