<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ArrowDownToLine,
  Check,
  ChevronLeft,
  ChevronRight,
  Network,
} from "@lucide/vue";
import type { Pack } from "./api";
import { t, intlLocale } from "./i18n";
const props = defineProps<{ log: string; packs: Pack[] }>();
type Event = { at: number; message: string; host?: string };
type Group = { name: string; at: number; verified: boolean; events: Event[] };
const groups = computed(() => {
  const rows: Group[] = [];
  const running = new Map<string, Group>();
  const names = new Map(props.packs.map((p) => [p.key, p.title]));
  names.set("voice", t("network.whisperTiny"));
  names.set("voice_hq", t("network.whisperSmall"));
  for (const line of props.log.trim().split(/\r?\n/).filter(Boolean)) {
    const match =
      /^(\d+) (téléchargement demandé|modèle vérifié) (\S+)(?: (.+))?$/.exec(
        line,
      );
    if (!match) {
      rows.push({
        name: t("network.event"),
        at: 0,
        verified: false,
        events: [{ at: 0, message: line }],
      });
      continue;
    }
    const [, stamp, action, key, url] = match,
      at = Number(stamp) * 1000,
      day = new Date(at).toISOString().slice(0, 10);
    const id = key + day;
    let g = running.get(id);
    if (!g) {
      g = { name: names.get(key) ?? key, at, verified: false, events: [] };
      running.set(id, g);
      rows.push(g);
    }
    g.at = at;
    let message = t("network.verified"),
      host = "";
    if (action === "téléchargement demandé") {
      message = t("network.requested");
      try {
        const uri = new URL(url);
        host = uri.hostname;
        message = decodeURIComponent(uri.pathname.split("/").pop() || message);
      } catch {}
    } else {
      g.verified = true;
      running.delete(id);
    }
    g.events.push({ at, message, host });
  }
  return rows.reverse().sort((a, b) => b.at - a.at);
});
const page = ref(0),
  pages = computed(() => Math.max(1, Math.ceil(groups.value.length / 5)));
watch(
  () => props.log,
  () => (page.value = 0),
);
const when = (at: number) =>
  at
    ? new Date(at).toLocaleString(intlLocale.value, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      })
    : "";
</script>
<template>
  <section class="network-history">
    <header>
      <Network aria-hidden="true" />
      <h3>{{ t("network.title") }}</h3>
    </header>
    <p v-if="!groups.length" class="network-empty">
      {{ t("network.empty") }}
    </p>
    <details
      v-for="(g, i) in groups.slice(page * 5, page * 5 + 5)"
      :key="page + ':' + i"
      class="network-event"
    >
      <summary>
        <span class="network-icon"
          ><Check v-if="g.verified" aria-hidden="true" /><ArrowDownToLine v-else aria-hidden="true" /></span
        ><span
          ><strong>{{ g.name }}</strong
          ><small
            >{{ g.verified ? t("network.verified") : t("network.requested") }} ·
            {{ when(g.at) }}</small
          ></span
        ><ChevronRight aria-hidden="true" />
      </summary>
      <ul>
        <li v-for="(event, j) in g.events" :key="j">
          <span>{{ event.message }}</span
          ><small>{{ event.host }} {{ when(event.at) }}</small>
        </li>
      </ul>
    </details>
    <nav v-if="pages > 1" :aria-label="t('network.pages')">
      <button :disabled="!page" @click="page--">
        <ChevronLeft aria-hidden="true" />{{ t("source.previous") }}</button
      ><span>{{ page + 1 }} / {{ pages }}</span
      ><button :disabled="page + 1 >= pages" @click="page++">
        {{ t("source.next") }}<ChevronRight aria-hidden="true" />
      </button>
    </nav>
  </section>
</template>
