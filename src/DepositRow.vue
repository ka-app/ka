<script setup lang="ts">
import {
  AudioLines,
  FileText,
  Image,
  StickyNote,
  File,
  Ellipsis,
  ArrowUpRight,
  Download,
  Trash2,
  Table2,
} from "@lucide/vue";
import {
  DropdownMenuRoot,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuSeparator,
} from "reka-ui";
import { day, kindLabel, type Item } from "./api";
import { t } from "./i18n";
defineProps<{ item: Item; processing: boolean }>();
const emit = defineEmits<{
  open: [];
  export: [];
  remove: [];
  context: [MouseEvent | KeyboardEvent];
}>();
const icons: Record<string, typeof File> = {
  audio: AudioLines,
  note: StickyNote,
  image: Image,
  pdf: FileText,
  texte: FileText,
  courriel: FileText,
  document: FileText,
  tableau: Table2,
};
const statusKeys = { pending: "ui.statusPending", voice: "ui.statusVoice", error: "ui.statusError" } as const;
const statusName = (status: string) => (status in statusKeys ? t(statusKeys[status as keyof typeof statusKeys]) : "");
</script>
<template>
  <div
    class="deposit-row"
    @contextmenu.prevent="emit('context', $event)"
    @keydown.shift.f10.prevent="emit('context', $event)"
  >
    <button class="deposit-open item-row" @click="emit('open')">
      <span class="deposit-icon"
        ><component :is="icons[item.kind] ?? File" aria-hidden="true" /></span
      ><span class="deposit-copy"
        ><strong>{{ item.title }}</strong
        ><small
          >{{ kindLabel(item.kind) }}<span aria-hidden="true">·</span>{{ day(item.created)
          }}<template v-if="statusName(item.status)"
            ><span aria-hidden="true">·</span
            >{{
              item.status === "pending" && processing
                ? t("ui.statusAnalysing")
                : statusName(item.status)
            }}</template
          ></small
        ></span
      >
    </button>
    <DropdownMenuRoot
      ><DropdownMenuTrigger
        class="more-button"
        :aria-label="t('ui.actionsFor', { title: item.title })"
        :title="t('ui.itemActions')"
        ><Ellipsis aria-hidden="true"
      /></DropdownMenuTrigger>
      <DropdownMenuPortal
        ><DropdownMenuContent
          class="deposit-menu"
          align="end"
          :side-offset="5"
          :collision-padding="8"
          ><DropdownMenuItem @select="emit('open')"
            ><ArrowUpRight aria-hidden="true" />{{ t("common.open") }}</DropdownMenuItem
          ><DropdownMenuItem @select="emit('export')"
            ><Download aria-hidden="true" />{{ t("app.exportPlain") }}</DropdownMenuItem
          ><DropdownMenuSeparator class="menu-separator" /><DropdownMenuItem
            @select="emit('remove')"
            ><Trash2 aria-hidden="true" />{{ t("common.deleteEllipsis") }}</DropdownMenuItem
          ></DropdownMenuContent
        ></DropdownMenuPortal
      ></DropdownMenuRoot
    >
  </div>
</template>
