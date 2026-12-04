<script setup lang="ts">
import { computed } from "vue";
import { Check, ChevronDown, Folder, Lock } from "@lucide/vue";
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "reka-ui";
import SpaceMark from "./SpaceMark.vue";
import { spaceColor, type Space } from "./api";
import { t } from "./i18n";

const props = defineProps<{
  spaces: Space[];
  modelValue: string;
}>();

const emit = defineEmits<{
  select: [string | null];
}>();

const current = computed(() => props.spaces.find((s) => s.id === props.modelValue));
</script>

<template>
  <DropdownMenuRoot>
    <DropdownMenuTrigger
      type="button"
      class="control space-picker-trigger"
      :aria-label="t('app.fileIn') + ' : ' + (current?.path ?? t('app.noSpace'))"
      :title="t('app.fileIn')"
    >
      <SpaceMark
        v-if="current"
        class="picker-mark"
        :name="current.name"
        :color="spaceColor(current)"
        :icon="current.icon"
      />
      <Folder v-else :size="14" class="picker-empty-icon" aria-hidden="true" />
      <span class="picker-label">{{ current ? current.path : t("app.noSpace") }}</span>
      <ChevronDown :size="13" class="picker-caret" aria-hidden="true" />
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent
        class="deposit-menu space-picker-menu"
        align="end"
        :side-offset="6"
        :collision-padding="10"
      >
        <DropdownMenuLabel class="picker-heading">{{ t("app.fileIn") }}</DropdownMenuLabel>
        <DropdownMenuItem
          class="picker-item"
          :class="{ chosen: !modelValue }"
          @select="emit('select', null)"
        >
          <span class="picker-none-badge" aria-hidden="true"><Folder :size="13" /></span>
          <span class="picker-item-name">{{ t("app.noSpace") }}</span>
          <Check v-if="!modelValue" :size="14" class="picker-check" :aria-label="t('ui.chosen')" />
        </DropdownMenuItem>
        <DropdownMenuSeparator v-if="spaces.length" class="menu-separator" />
        <DropdownMenuItem
          v-for="s in spaces"
          :key="s.id"
          class="picker-item"
          :class="{ chosen: modelValue === s.id }"
          @select="emit('select', s.id)"
        >
          <SpaceMark
            class="picker-mark"
            :name="s.name"
            :color="spaceColor(s)"
            :icon="s.icon"
          />
          <span class="picker-item-name">{{ s.path }}</span>
          <Lock v-if="s.sealed" :size="12" class="picker-lock" aria-hidden="true" />
          <Check v-if="modelValue === s.id" :size="14" class="picker-check" :aria-label="t('ui.chosen')" />
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style scoped>
.space-picker-trigger {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 32px;
  max-width: 260px;
  padding: 0 10px;
  font-size: 13px;
  font-weight: 500;
  color: var(--fg);
}
.picker-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.picker-empty-icon {
  flex: none;
  color: var(--muted);
}
.picker-caret {
  flex: none;
  color: var(--muted);
  margin-left: 1px;
  transition: transform var(--spring-fast);
}
.space-picker-trigger[data-state="open"] .picker-caret {
  transform: rotate(180deg);
}
.picker-mark {
  --mark: 19px;
}
</style>

<style>
.space-picker-menu {
  min-width: 220px;
  max-width: min(320px, calc(100vw - 24px));
  max-height: 300px;
  overflow-y: auto;
  z-index: 60 !important;
}
.space-picker-menu .picker-heading {
  padding: 5px 10px 4px;
  font-size: 11px;
  font-weight: 550;
  color: var(--muted);
  user-select: none;
}
.space-picker-menu .picker-item {
  gap: 9px;
  padding: 7px 10px;
}
.space-picker-menu .picker-item.chosen {
  font-weight: 550;
  color: var(--fg);
}
.space-picker-menu .picker-item-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.space-picker-menu .picker-mark {
  --mark: 20px;
}
.space-picker-menu .picker-none-badge {
  display: grid;
  place-items: center;
  flex: none;
  width: 20px;
  height: 20px;
  border-radius: 6px;
  background: var(--hover);
  color: var(--muted);
}
.space-picker-menu .picker-lock {
  flex: none;
  color: var(--muted);
  opacity: 0.8;
}
.space-picker-menu .picker-check {
  flex: none;
  color: var(--fg);
  margin-left: auto;
}
</style>
