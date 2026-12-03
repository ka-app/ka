<script setup lang="ts">
import { t } from "./i18n";
defineProps<{ active: boolean }>();
</script>
<template>
  <div class="voice-activity" role="status">
    <span class="voice-wave" :class="{ playing: active }" aria-hidden="true"
      ><i v-for="n in 9" :key="n" :style="{ '--bar': n }"
    /></span>
    <div>
      <strong>{{
        active ? t("ui.voiceAnalysing") : t("ui.voiceWaiting")
      }}</strong>
    </div>
  </div>
</template>
