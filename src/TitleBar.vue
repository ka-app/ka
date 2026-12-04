<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, Copy, X } from "@lucide/vue";
import { t, errorText } from "./i18n";
const emit = defineEmits<{ home: []; error: [string] }>();
const win = getCurrentWindow(),
  maximized = ref(false);
let stop: (() => void) | undefined;
async function sync() {
  maximized.value = await win.isMaximized();
}
async function control(fn: () => Promise<unknown>) {
  try {
    await fn();
  } catch (err) {
    emit("error", errorText(err));
  }
}
onMounted(async () => {
  await control(sync);
  stop = await win.onResized(() => void control(sync));
});
onBeforeUnmount(() => stop?.());
</script>
<template>
  <header class="windowbar" data-tauri-drag-region>
    <button class="brand" :aria-label="t('ui.brandHome')" @click="emit('home')">
      <img src="../src-tauri/icons/icon.png" width="23" height="23" alt="" class="brand-avatar" /> Ka<span class="worddot" aria-hidden="true">.</span>
    </button>
    <div class="drag-space" data-tauri-drag-region></div>
    <div class="window-controls">
      <button
        :aria-label="t('ui.minimize')"
        :title="t('ui.minimize')"
        @click="control(() => win.minimize())"
      >
        <Minus aria-hidden="true" />
      </button>
      <button
        :aria-label="maximized ? t('ui.unmaximize') : t('ui.maximize')"
        :title="maximized ? t('ui.unmaximize') : t('ui.maximize')"
        @click="control(() => win.toggleMaximize())"
      >
        <Copy v-if="maximized" aria-hidden="true" /><Square v-else aria-hidden="true" />
      </button>
      <button
        class="close-window"
        :aria-label="t('ui.closeWindow')"
        :title="t('ui.closeWindow')"
        @click="control(() => win.close())"
      >
        <X aria-hidden="true" />
      </button>
    </div>
  </header>
</template>
