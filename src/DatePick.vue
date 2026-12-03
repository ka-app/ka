<script setup lang="ts">
// Le choix de date de la bibliothèque : un bouton qui ouvre le calendrier.
import { ref } from "vue";
import { CalendarDays } from "@lucide/vue";
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from "reka-ui";
import MiniCalendar from "./MiniCalendar.vue";
import { shortDay } from "./dates";
import { t } from "./i18n";

defineProps<{ day: string; empty: string; label: string }>();
const emit = defineEmits<{ "update:day": [string] }>();
const open = ref(false);
function pick(next: string) {
  emit("update:day", next);
  open.value = false;
}
</script>
<template>
  <PopoverRoot v-model:open="open">
    <PopoverTrigger type="button" class="control pick" :aria-label="label">
      <CalendarDays :size="13" aria-hidden="true" />{{ day ? shortDay(day) : empty }}
    </PopoverTrigger>
    <PopoverPortal>
      <PopoverContent class="date-pop" :side-offset="6" align="start" :collision-padding="8" @escape-key-down.stop>
        <MiniCalendar :day="day" @update:day="pick" />
        <button v-if="day" type="button" class="control" @click="pick('')">{{ t("ui.noDate") }}</button>
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>
<style scoped>
.pick{display:inline-flex;gap:.35rem;align-items:center;font-size:.78rem}
</style>
