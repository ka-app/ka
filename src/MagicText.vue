<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";

const props = defineProps<{ text: string }>();

const run = ref(0);
const animating = ref(false);
let doneTimer: ReturnType<typeof setTimeout> | undefined;

type Token = { chars: { ch: string; idx: number }[]; space: boolean };

const layout = computed(() => {
  const tokens: Token[] = [];
  let idx = 0;
  for (const part of props.text.split(/(\s+)/)) {
    if (!part) continue;
    if (/^\s+$/.test(part)) {
      tokens.push({ chars: [{ ch: part, idx }], space: true });
      idx += part.length;
    } else {
      const chars = Array.from(part).map((ch) => ({ ch, idx: idx++ }));
      tokens.push({ chars, space: false });
    }
  }
  const total = Math.max(idx, 1);
  const stepMs = total <= 1 ? 0 : Math.min(16, 165 / (total - 1));
  return { tokens, total, stepMs };
});

watch(
  () => props.text,
  (next, prev) => {
    if (next === prev) return;
    if (typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches) {
      animating.value = false;
      return;
    }
    clearTimeout(doneTimer);
    run.value++;
    animating.value = true;
    const { total, stepMs } = layout.value;
    doneTimer = setTimeout(() => {
      animating.value = false;
    }, Math.round(stepMs * Math.max(total - 1, 0) + 170));
  },
);

onBeforeUnmount(() => clearTimeout(doneTimer));
</script>

<template>
  <span v-if="animating" :key="run" class="magic-text">
    <span class="visually-hidden">{{ text }}</span>
    <template v-for="(tok, ti) in layout.tokens" :key="ti">
      <template v-if="tok.space">{{ tok.chars[0].ch }}</template>
      <span v-else class="magic-word" aria-hidden="true">
        <span
          v-for="c in tok.chars"
          :key="c.idx"
          class="magic-ch"
          :style="{ '--d': Math.round(c.idx * layout.stepMs) + 'ms' }"
          >{{ c.ch }}</span
        >
      </span>
    </template>
  </span>
  <span v-else class="magic-text">{{ text }}</span>
</template>

<style scoped>
.magic-text {
  display: inline;
}
.magic-word {
  display: inline-block;
  white-space: nowrap;
}
.magic-ch {
  display: inline-block;
  animation: magic-write 130ms cubic-bezier(0.22, 1, 0.36, 1) var(--d, 0ms) both;
}
@keyframes magic-write {
  0% {
    opacity: 0;
    filter: blur(1.4px);
    transform: translateX(-2px);
  }
  100% {
    opacity: 1;
    filter: blur(0);
    transform: translateX(0);
  }
}
@media (prefers-reduced-motion: reduce) {
  .magic-ch {
    animation: none;
  }
}
</style>
