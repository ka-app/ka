<script setup lang="ts">
// Le choix de l'importance : le menu déroulant de la bibliothèque, ouvert par un drapeau.
import { Check, Flag } from "@lucide/vue";
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuTrigger } from "reka-ui";
import { type Level } from "./taskOrder";
import { levelName, levels } from "./taskLabels";
import { t } from "./i18n";

defineProps<{ level: Level; label: string; named?: boolean }>();
const emit = defineEmits<{ pick: [Level] }>();
</script>
<template>
  <DropdownMenuRoot>
    <DropdownMenuTrigger type="button" :class="[named ? 'control named' : 'flag', level || 'none']" :aria-label="label" :title="t('ui.priority')">
      <Flag :size="13" aria-hidden="true" /><template v-if="named">{{ level ? levelName(level) : t("ui.priority") }}</template>
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent class="deposit-menu priority-menu" align="end" :side-offset="4" :collision-padding="8">
        <DropdownMenuItem v-for="[key, name] in levels" :key="key" :class="key || 'none'" @select="emit('pick', key)">
          <Flag :size="14" aria-hidden="true" />{{ name }}<Check v-if="key === level" :size="14" class="current" :aria-label="t('ui.chosen')" />
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>
<style scoped>
.named{display:inline-flex;gap:.35rem;align-items:center;font-size:.78rem}
.flag{display:grid;place-items:center;width:28px;height:28px;border-radius:8px;color:var(--muted)}
.flag:hover{background:var(--hover)}
.urgent{color:var(--warm)}
.urgent :deep(svg){fill:currentColor}
.high{color:var(--warm)}
</style>
