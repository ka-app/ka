<script setup lang="ts">
// Le calendrier de Fluid Functionalism (jour choisi plein, aujourd'hui en gras, survol qui glisse),
// posé sur le calendrier accessible de reka-ui : clavier et lecteurs d'écran sont gérés par lui.
import { computed } from "vue";
import { ChevronLeft, ChevronRight } from "@lucide/vue";
import { parseDate, type DateValue } from "@internationalized/date";
import {
  CalendarCell,
  CalendarCellTrigger,
  CalendarGrid,
  CalendarGridBody,
  CalendarGridHead,
  CalendarGridRow,
  CalendarHeadCell,
  CalendarHeader,
  CalendarHeading,
  CalendarNext,
  CalendarPrev,
  CalendarRoot,
} from "reka-ui";
import { t, intlLocale } from "./i18n";

const props = defineProps<{
  /** Le jour choisi, AAAA-MM-JJ, ou vide. */
  day: string;
  /** Les jours qui portent un rappel. */
  marks?: Map<string, "late" | "due">;
}>();
const emit = defineEmits<{ "update:day": [string] }>();
const value = computed(() => (props.day ? parseDate(props.day) : undefined));
const pick = (next: unknown) => emit("update:day", next ? (next as DateValue).toString() : "");
</script>
<template>
  <CalendarRoot
    v-slot="{ weekDays, grid }"
    class="calendar"
    :locale="intlLocale"
    weekday-format="short"
    :week-starts-on="1"
    fixed-weeks
    :model-value="value"
    :default-placeholder="value"
    @update:model-value="pick"
  >
    <CalendarHeader class="head">
      <CalendarHeading class="month" />
      <CalendarPrev class="turn" :aria-label="t('calendar.prevMonth')"><ChevronLeft :size="16" aria-hidden="true" /></CalendarPrev>
      <CalendarNext class="turn" :aria-label="t('calendar.nextMonth')"><ChevronRight :size="16" aria-hidden="true" /></CalendarNext>
    </CalendarHeader>
    <div v-fluid="{ items: '.day:not([data-outside-view])', selected: '.day[data-selected]' }">
      <CalendarGrid v-for="month in grid" :key="month.value.toString()" class="grid">
        <CalendarGridHead class="part">
          <CalendarGridRow class="week">
            <CalendarHeadCell v-for="name in weekDays" :key="name" class="name">{{ name.slice(0, 2) }}</CalendarHeadCell>
          </CalendarGridRow>
        </CalendarGridHead>
        <CalendarGridBody class="part">
          <CalendarGridRow v-for="(week, i) in month.rows" :key="i" class="week">
            <CalendarCell v-for="date in week" :key="date.toString()" :date="date" class="cell">
              <CalendarCellTrigger :day="date" :month="month.value" class="day" :data-day="date.toString()">
                {{ date.day }}
                <i v-if="marks?.has(date.toString())" :class="marks.get(date.toString())" aria-hidden="true"></i>
              </CalendarCellTrigger>
            </CalendarCell>
          </CalendarGridRow>
        </CalendarGridBody>
      </CalendarGrid>
    </div>
  </CalendarRoot>
</template>
<style scoped>
.calendar{display:grid;gap:4px;user-select:none}
.head{display:flex;gap:4px;align-items:center}
.month{order:0;margin-right:auto;font-size:.88rem;font-weight:550}
.month::first-letter{text-transform:uppercase}
.turn{order:1;display:grid;place-items:center;width:28px;height:28px;border-radius:8px;color:var(--muted)}
.turn:hover:not(:disabled){background:var(--hover);color:inherit}
.grid,.part{display:block;width:100%}
.week{display:grid;grid-template-columns:repeat(7,minmax(0,1fr))}
.name{padding:2px 0;font-size:.72rem;font-weight:400;color:var(--muted);text-align:center}
.cell{display:grid;place-items:center;padding:1px 0}
.day{position:relative;display:grid;place-items:center;width:100%;max-width:44px;height:var(--day,30px);border-radius:8px;font-size:.82rem;font-variant-numeric:tabular-nums;cursor:pointer;animation:fluid-in 160ms ease-out}
.day[data-outside-view]{opacity:.28}
.day[data-today]{font-weight:700;box-shadow:inset 0 0 0 1px var(--border)}
.day[data-selected]{color:var(--surface-1);font-weight:550}
:deep(.fluid-chosen){background:var(--fg)}
i{position:absolute;bottom:3px;left:50%;width:5px;height:5px;margin-left:-2.5px;border-radius:50%;background:var(--fg)}
i.late{background:var(--warm)}
.day[data-selected] i{background:var(--surface-1)}
</style>
