<script setup lang="ts">
// L'indicateur d'attente de Fluid Functionalism (MIT) : un trait passe du cercle au signe infini, et le texte
// est parcouru d'un reflet. Le texte dit ce que Coffre fait vraiment.
defineProps<{ label: string }>();
const circle = "M12 6 C15.3 6 18 8.7 18 12 C18 15.3 15.3 18 12 18 C8.7 18 6 15.3 6 12 C6 8.7 8.7 6 12 6";
const eight = "M12 12 C14 8.5 21 7.5 21 12 C21 16.5 14 15.5 12 12 C10 8.5 3 7.5 3 12 C3 16.5 10 15.5 12 12";
const frames = [circle, eight, circle, eight, circle].join(";");
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
</script>
<template>
  <span class="thinking" role="status">
    <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">
      <path :d="reduced ? eight : circle" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
        <animate v-if="!reduced" attributeName="d" :values="frames" dur="6s" repeatCount="indefinite" calcMode="spline" keyTimes="0;0.25;0.5;0.75;1" keySplines="0.4 0 0.2 1;0.4 0 0.2 1;0.4 0 0.2 1;0.4 0 0.2 1" />
      </path>
    </svg>
    <span class="shimmer-text">{{ label }}</span>
  </span>
</template>
