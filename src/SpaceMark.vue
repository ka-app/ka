<script setup lang="ts">
// La pastille d'un espace : un fond léger de sa couleur, avec sa lettre, son icône ou son emoji.
import { computed } from "vue";
import { spaceIcons } from "./spaceIcons";

const props = defineProps<{ name: string; color: string; icon?: string | null }>();
const symbol = computed(() => (props.icon?.startsWith("icon:") ? spaceIcons[props.icon.slice(5)] : undefined));
const emoji = computed(() => (props.icon?.startsWith("emoji:") ? props.icon.slice(6) : ""));
const initial = computed(() => [...props.name.trim()][0]?.toLocaleUpperCase() ?? "?");
</script>
<template>
  <span class="space-mark" :style="{ '--c': color }" aria-hidden="true">
    <span v-if="emoji" class="emoji">{{ emoji }}</span>
    <component :is="symbol" v-else-if="symbol" class="symbol" />
    <template v-else>{{ initial }}</template>
  </span>
</template>
<style scoped>
.space-mark{display:grid;place-items:center;flex:none;width:var(--mark,36px);height:var(--mark,36px);border-radius:calc(var(--mark,36px) * .31);
  font-size:calc(var(--mark,36px) * .4);font-weight:700;line-height:1;background:color-mix(in srgb,var(--c) 18%,transparent);
  /* La couleur choisie reste lisible : éclaircie sur fond sombre, foncée sur fond clair. */
  color:light-dark(oklch(from var(--c) min(l,.46) c h),oklch(from var(--c) max(l,.78) c h))}
.symbol{width:52%;height:52%;stroke-width:1.9}
.emoji{font-family:"Segoe UI Emoji","Apple Color Emoji",sans-serif;font-size:1.2em;font-weight:400}
</style>
