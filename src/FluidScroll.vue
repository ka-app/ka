<script setup lang="ts">
// La zone de défilement de Fluid Functionalism (MIT) sur les briques reka-ui : un curseur fin de 4 px qui
// s'élargit à 6 px quand on l'approche, apparaît en défilant ou au survol, et un fondu de 48 px aux bords
// qui ont encore du contenu.
import { ScrollAreaRoot, ScrollAreaScrollbar, ScrollAreaThumb, ScrollAreaViewport } from "reka-ui";
</script>
<template>
  <ScrollAreaRoot class="fluid-scroll" type="hover" :scroll-hide-delay="600">
    <ScrollAreaViewport class="fluid-viewport scroll-fade" tabindex="0">
      <slot />
    </ScrollAreaViewport>
    <ScrollAreaScrollbar class="fluid-bar" orientation="vertical">
      <ScrollAreaThumb class="fluid-thumb" />
    </ScrollAreaScrollbar>
  </ScrollAreaRoot>
</template>
