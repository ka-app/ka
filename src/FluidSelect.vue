<script setup lang="ts">
import { computed } from "vue";
import { Check, ChevronDown } from "@lucide/vue";
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuTrigger,
} from "reka-ui";
import { t } from "./i18n";

export type SelectOption = {
  value: string;
  label: string;
  lang?: string;
  disabled?: boolean;
};

const props = withDefaults(
  defineProps<{
    modelValue: string;
    options: SelectOption[];
    placeholder?: string;
    ariaLabel?: string;
    align?: "start" | "center" | "end";
    full?: boolean;
  }>(),
  {
    align: "start",
    full: false,
  },
);

const emit = defineEmits<{
  "update:modelValue": [string];
  change: [string];
}>();

const current = computed(() => props.options.find((o) => o.value === props.modelValue));

function pick(value: string) {
  if (value !== props.modelValue) {
    emit("update:modelValue", value);
    emit("change", value);
  }
}
</script>

<template>
  <DropdownMenuRoot>
    <DropdownMenuTrigger
      type="button"
      class="control fluid-select-trigger"
      :class="{ full, empty: !current }"
      :aria-label="ariaLabel"
      @click.stop
    >
      <span class="fluid-select-label" :lang="current?.lang">{{
        current ? current.label : placeholder || ""
      }}</span>
      <ChevronDown :size="14" class="fluid-select-caret" aria-hidden="true" />
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent
        class="deposit-menu fluid-select-menu"
        :align="align"
        :side-offset="5"
        :collision-padding="10"
      >
        <DropdownMenuItem
          v-for="opt in options"
          :key="opt.value"
          class="fluid-select-item"
          :class="{ chosen: opt.value === modelValue }"
          :disabled="opt.disabled"
          @select="pick(opt.value)"
        >
          <span class="fluid-select-item-label" :lang="opt.lang">{{ opt.label }}</span>
          <Check
            v-if="opt.value === modelValue"
            :size="14"
            class="fluid-select-check"
            :aria-label="t('ui.chosen')"
          />
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style scoped>
.fluid-select-trigger {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  height: 34px;
  min-width: 112px;
  max-width: 100%;
  padding: 0 11px;
  border: 1px solid var(--border);
  border-radius: 9px;
  background: var(--hover);
  color: var(--fg);
  font-size: 13px;
  font-weight: 500;
  line-height: 1.2;
}
.fluid-select-trigger.full {
  width: 100%;
}
.fluid-select-trigger.empty {
  color: var(--muted);
}
.fluid-select-trigger:hover:not(:disabled) {
  background: var(--active);
  border-color: color-mix(in srgb, var(--fg) 24%, transparent);
}
.fluid-select-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.fluid-select-caret {
  flex: none;
  color: var(--muted);
  transition: transform var(--spring-fast);
}
.fluid-select-trigger[data-state="open"] .fluid-select-caret {
  transform: rotate(180deg);
}
</style>

<style>
.fluid-select-menu {
  min-width: var(--reka-dropdown-menu-trigger-width, 160px);
  max-width: min(340px, calc(100vw - 24px));
  max-height: 290px;
  overflow-y: auto;
  z-index: 65 !important;
}
[data-reka-popper-content-wrapper]:has(.fluid-select-menu),
[data-reka-popper-content-wrapper]:has(.space-picker-menu) {
  z-index: 65 !important;
}
.fluid-select-menu .fluid-select-item {
  gap: 10px;
  padding: 7px 10px;
}
.fluid-select-menu .fluid-select-item.chosen {
  font-weight: 550;
  color: var(--fg);
}
.fluid-select-menu .fluid-select-item-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.fluid-select-menu .fluid-select-check {
  flex: none;
  color: var(--fg);
  margin-left: auto;
}
</style>
