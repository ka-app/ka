<script setup lang="ts">
// L'apparence d'un espace : sa lettre, une icône ou un emoji, sur la couleur choisie.
import { computed, ref } from "vue";
import { Check, Plus } from "@lucide/vue";
import { colorName, spaceColors } from "./api";
import { t } from "./i18n";
import FluidScroll from "./FluidScroll.vue";
import SpaceMark from "./SpaceMark.vue";
import { firstEmoji, spaceEmojis, spaceIcons } from "./spaceIcons";

/** `color` : la couleur affichée ; `custom` : vrai si elle a été choisie (sinon elle suit l'ordre de création). */
const props = defineProps<{ name: string; color: string; custom: boolean; icon: string }>();
const emit = defineEmits<{ color: [string]; icon: [string] }>();
type Tab = "letter" | "icon" | "emoji";
const tab = ref<Tab>(props.icon.startsWith("icon:") ? "icon" : props.icon.startsWith("emoji:") ? "emoji" : "letter");
const tabs = computed((): [Tab, string][] => [["letter", t("look.letter")], ["icon", t("look.icon")], ["emoji", t("look.emoji")]]);
const typed = ref("");
const initial = computed(() => [...props.name.trim()][0]?.toLocaleUpperCase() ?? "?");
function open(next: Tab) {
  tab.value = next;
  if (next === "letter") emit("icon", "");
}
function paste() {
  const found = firstEmoji(typed.value);
  if (found) emit("icon", "emoji:" + found);
  typed.value = found;
}
</script>
<template>
  <div class="picker">
    <div class="preview" :style="{ '--mark': '48px' }">
      <SpaceMark :name="name || '?'" :color="color" :icon="icon" />
      <div v-fluid="{ items: 'button', selected: '[aria-pressed=true]' }" class="kinds" role="group" :aria-label="t('look.badgeShows')">
        <button v-for="[key, label] in tabs" :key="key" type="button" :aria-pressed="tab === key" @click="open(key)">{{ label }}</button>
      </div>
    </div>
    <p v-if="tab === 'letter'" class="hint">{{ t("look.firstLetter", { letter: initial }) }}</p>
    <FluidScroll v-else-if="tab === 'icon'" class="grid-box">
      <div v-fluid="{ items: 'button', selected: '[aria-pressed=true]' }" class="grid" role="group" :aria-label="t('look.icons')">
        <button v-for="(component, key) in spaceIcons" :key="key" type="button" :aria-label="t('look.iconNamed', { name: key })" :aria-pressed="icon === 'icon:' + key" @click="emit('icon', 'icon:' + key)">
          <component :is="component" :size="18" aria-hidden="true" />
        </button>
      </div>
    </FluidScroll>
    <template v-else>
      <FluidScroll class="grid-box">
        <div v-fluid="{ items: 'button', selected: '[aria-pressed=true]' }" class="grid emojis" role="group" :aria-label="t('look.emojis')">
          <button v-for="e in spaceEmojis" :key="e" type="button" :aria-label="'Emoji ' + e" :aria-pressed="icon === 'emoji:' + e" @click="emit('icon', 'emoji:' + e)">{{ e }}</button>
        </div>
      </FluidScroll>
      <input v-model="typed" class="own" maxlength="16" :placeholder="t('look.otherEmojiHint')" :aria-label="t('look.otherEmoji')" @input="paste" @keydown.enter.prevent />
    </template>
    <div class="colors" role="group" :aria-label="t('look.spaceColor')">
      <button v-for="[key, hex] in spaceColors" :key="hex" type="button" class="swatch" :style="{ '--c': hex }" :aria-label="colorName(key)" :title="colorName(key)" :aria-pressed="color.toLowerCase() === hex.toLowerCase()" @click="emit('color', hex)">
        <Check v-if="color.toLowerCase() === hex.toLowerCase()" :size="13" aria-hidden="true" />
      </button>
      <label class="swatch more" :title="t('look.otherColor')"><Plus :size="13" aria-hidden="true" /><input type="color" :aria-label="t('look.otherColor')" :value="color" @change="emit('color', ($event.target as HTMLInputElement).value)" /></label>
      <button v-if="custom" type="button" class="auto" @click="emit('color', '')">{{ t("look.automatic") }}</button>
    </div>
  </div>
</template>
<style scoped>
.picker{display:grid;gap:10px;min-width:0}
.preview{display:flex;gap:12px;align-items:center}
.kinds{display:flex;gap:2px;flex:1}
.kinds button{flex:1;padding:6px 4px;border-radius:8px;font-size:12.5px;color:var(--muted)}
.kinds button[aria-pressed=true]{color:var(--fg)}
.hint{margin:0;font-size:12.5px;color:var(--muted)}
.grid-box{height:148px;border:1px solid var(--hairline);border-radius:12px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(32px,1fr));gap:2px;padding:6px 10px 6px 6px}
.grid button{display:grid;place-items:center;height:32px;border-radius:8px;color:var(--muted)}
.grid button[aria-pressed=true]{color:var(--fg)}
.emojis button{font-family:"Segoe UI Emoji","Apple Color Emoji",sans-serif;font-size:18px}
.own{width:100%;padding:7px 10px;font-size:12.5px;color:inherit}
.colors{display:flex;gap:7px;flex-wrap:wrap;align-items:center}
.swatch{position:relative;display:grid;place-items:center;width:24px;height:24px;padding:0;border-radius:50%;background:var(--c);color:#17171a;cursor:pointer;transition:scale 80ms ease}
.swatch:hover{scale:1.1}
.swatch[aria-pressed=true]{box-shadow:0 0 0 2px var(--surface-3),0 0 0 3.5px var(--fg)}
.more{background:var(--hover);color:var(--muted)}
.more:focus-within{outline:1px solid var(--fg-muted);outline-offset:2px}
.more input{position:absolute;inset:0;width:100%;height:100%;opacity:0;cursor:pointer}
.auto{margin-left:auto;padding:3px 6px;border-radius:6px;font-size:12px;color:var(--muted);text-decoration:underline}
</style>
