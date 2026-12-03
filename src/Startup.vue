<script setup lang="ts">
// Premier lancement : profil choisi d'après la machine, téléchargement vérifié des modèles,
// et vérification des mises à jour uniquement si la personne l'a demandé.
import { computed, onMounted, ref } from "vue";
import { call, size } from "./api";
import { downloadPacks, transfer, transferResult } from "./downloads";
import { t, errorText, type Key } from "./i18n";

type Machine = {
  os: string;
  arch: string;
  ramMib: number;
  threads: number;
  gpus: { name: string; totalMib: number; integrated: boolean }[];
  runtimes: string[];
  profile: { tier: string; writer: string | null; backend: string; packs: string[]; reasons: string[] };
  recommended: string;
  saved: boolean;
  missing: string[];
  missingBytes: number;
  updates: boolean;
  updateChannel: boolean;
};
// Les textes des profils sont dans src/locales/startup.ts (tier_<clé>, tierDetail_<clé>).
const tiers: Record<string, { writer: string | null }> = {
  minimal: { writer: null },
  leger: { writer: "writer" },
  standard: { writer: "gemma" },
  confort: { writer: "writer_large" },
};
const tierTitle = (key: string) => t(`startup.tier_${key}` as Key);
const tierDetail = (key: string) => t(`startup.tierDetail_${key}` as Key);
const backendName = (key: string) =>
  ["cuda", "vulkan", "metal", "cpu"].includes(key) ? t(`startup.backend_${key}` as Key) : t("startup.backend_cpu");
const machine = ref<Machine>(),
  open = ref(false),
  tier = ref(""),
  updates = ref(false),
  offline = ref(false),
  error = ref(""),
  newVersion = ref("");
const packSizes = ref<Record<string, { size: number; ready: boolean }>>({});
const pending = computed(() => {
  const chosen = tiers[tier.value];
  if (!machine.value || !chosen) return 0;
  const keys = ["search", "entities", "rank", "parakeet", ...(chosen.writer ? ["verify", chosen.writer] : [])];
  return keys.reduce((n, k) => n + (packSizes.value[k] && !packSizes.value[k].ready ? packSizes.value[k].size : 0), 0);
});
const gpuLine = computed(() => {
  const g = machine.value?.gpus.filter((x) => !x.integrated || machine.value?.os === "macos") ?? [];
  return g.length
    ? g.map((x) => `${x.name} (${t("data.gb", { n: (x.totalMib / 1024).toFixed(1) })})`).join(", ")
    : t("startup.noGpu");
});
async function load() {
  machine.value = await call<Machine>("machine");
  const packs = await call<{ key: string; size: number; ready: boolean }[]>("packs");
  packSizes.value = Object.fromEntries(packs.map((p) => [p.key, p]));
  tier.value ||= machine.value.profile.tier;
  updates.value = machine.value.updates;
}
async function start(download: boolean) {
  error.value = "";
  try {
    machine.value = await call<Machine>("profile_set", { tier: tier.value, updates: updates.value });
    if (!download) {
      open.value = false;
      return;
    }
    await downloadPacks();
    await load();
    if (machine.value.missing.length) error.value = transferResult.value;
    else open.value = false;
  } catch (e) {
    error.value = errorText(e);
  }
}
onMounted(async () => {
  try {
    await load();
    offline.value = (await call<{ offline: boolean }>("models_context")).offline;
    open.value = !machine.value!.saved && machine.value!.missing.length > 0;
    if (machine.value!.updates && machine.value!.updateChannel && !offline.value) {
      const r = await call<{ available: boolean; version?: string }>("update_check");
      if (r.available) newVersion.value = r.version ?? "";
    }
  } catch {
    // Sans réponse du cœur, l'écran habituel reste utilisable.
  }
});
</script>

<template>
  <div v-if="open && machine" class="veil centered startup">
    <section class="sheet" role="dialog" aria-labelledby="startup-title">
      <h2 id="startup-title">{{ t("startup.title") }}</h2>
      <p class="secondary">
        {{ t("startup.machine", { ram: (machine.ramMib / 1024).toFixed(0), threads: machine.threads, gpus: gpuLine }) }}
        {{ t("startup.computedOn", { backend: backendName(machine.profile.backend) }) }}
      </p>
      <fieldset class="tiers" :disabled="!!transfer">
        <label v-for="key in Object.keys(tiers)" :key="key" :class="{ chosen: tier === key }">
          <input v-model="tier" type="radio" name="tier" :value="key" />
          <span
            ><strong>{{ tierTitle(key) }}</strong
            ><template v-if="key === machine.recommended"> · {{ t("startup.recommended") }}</template><small>{{ tierDetail(key) }}</small></span
          >
        </label>
      </fieldset>
      <label v-if="machine.updateChannel" class="check">
        <input v-model="updates" type="checkbox" :disabled="!!transfer" />
        <span
          >{{ t("startup.notifyUpdates") }}
          <small>{{ t("settings.updatesPrivacy") }}</small></span
        >
      </label>
      <p v-if="offline" class="notice">
        {{ t("startup.offline") }}
      </p>
      <div v-if="transfer" class="transfer" role="status">
        {{ transfer.step }} / {{ transfer.count }} · {{ transfer.pct }} %
        <progress :value="transfer.pct" max="100"></progress>
        <small>{{ t("startup.sha") }}</small>
      </div>
      <p v-if="error" class="notice" role="alert">{{ error }}</p>
      <div class="actions">
        <button class="action-button" :disabled="offline || !!transfer" @click="start(true)">
          {{ t("startup.download", { size: size(pending) }) }}
        </button>
        <button class="small-link" :disabled="!!transfer" @click="start(false)">{{ t("startup.later") }}</button>
      </div>
      <p class="secondary fine">
        {{ t("startup.source") }}
      </p>
    </section>
  </div>
  <div v-if="newVersion" class="startup-update notice" role="status">
    {{ t("startup.newVersion", { v: newVersion }) }}
    <button class="small-link" @click="newVersion = ''">{{ t("common.close") }}</button>
  </div>
</template>

<style scoped>
.startup {
  z-index: 20;
}
.startup h2 {
  margin: 0 0 8px;
  font-size: 1.25rem;
}
.tiers {
  border: 0;
  padding: 0;
  margin: 16px 0;
  display: grid;
  gap: 6px;
}
.tiers label,
.check {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 9px 11px;
  border-radius: 9px;
  border: 1px solid var(--line);
  cursor: pointer;
}
.tiers label.chosen {
  border-color: var(--accent);
}
.tiers small,
.check small {
  display: block;
  color: var(--muted);
}
.check {
  border: 0;
  padding: 4px 0;
  margin-bottom: 12px;
}
.transfer {
  display: grid;
  gap: 6px;
  margin: 10px 0;
}
.transfer progress {
  width: 100%;
}
.transfer small,
.fine {
  color: var(--muted);
  font-size: 0.85em;
}
.actions {
  display: flex;
  gap: 14px;
  align-items: center;
  margin-top: 8px;
}
.startup-update {
  position: fixed;
  right: 16px;
  bottom: 16px;
  z-index: 15;
  max-width: 360px;
}
</style>
