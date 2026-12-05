<script setup lang="ts">
// Fiche rapide « Nouvelle équipe / projet » : crée en une action la note structurée et tous les liens du graphe.
import { computed, ref } from "vue";
import { Users, X } from "@lucide/vue";
import { call } from "./api";
import type { GraphNode } from "./relations";
import { t, errorText } from "./i18n";

const props = defineProps<{
  session: string;
  space: string;
  nodes: GraphNode[];
}>();
const emit = defineEmits<{
  close: [];
  created: [{ docId: string; nodeId: string; links: number }];
}>();

const kind = ref<"ORG" | "PROJECT">("ORG"),
  name = ref(""),
  parent = ref(""),
  location = ref(""),
  leads = ref(""),
  manager = ref(""),
  members = ref(""),
  includeMe = ref(false),
  projects = ref(""),
  busy = ref(false),
  issue = ref("");

const orgNames = computed(() =>
  [...new Set(props.nodes.filter((n) => n.kind === "ORG").map((n) => n.label))].sort(),
);
const locNames = computed(() =>
  [...new Set(props.nodes.filter((n) => n.kind === "LOC").map((n) => n.label))].sort(),
);
const peopleNames = computed(() =>
  [...new Set(props.nodes.filter((n) => n.kind === "PER").map((n) => n.label))].sort(),
);

const splitList = (raw: string) =>
  raw
    .split(/[\n,;]+/)
    .map((s) => s.trim())
    .filter(Boolean);

async function submit() {
  if (!name.value.trim() || busy.value) return;
  busy.value = true;
  issue.value = "";
  try {
    const res = await call<{ docId: string; nodeId: string; links: number }>("team_create", {
      session: props.session,
      space: props.space || null,
      kind: kind.value,
      name: name.value.trim(),
      parent: parent.value.trim(),
      location: location.value.trim(),
      manager: manager.value.trim(),
      leads: splitList(leads.value),
      members: splitList(members.value),
      includeMe: includeMe.value,
      projects: splitList(projects.value),
    });
    emit("created", res);
  } catch (e) {
    issue.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="team-veil" @click.self="emit('close')">
    <form class="team-sheet" @submit.prevent="submit" @keydown.esc.stop.prevent="emit('close')">
      <header class="team-head">
        <h2><Users :size="18" aria-hidden="true" />{{ t("graphPage.teamTitle") }}</h2>
        <button type="button" class="icon-action" :aria-label="t('common.close')" @click="emit('close')">
          <X :size="15" aria-hidden="true" />
        </button>
      </header>
      <div class="kind-switch" role="group" :aria-label="t('graphPage.teamKind')">
        <button type="button" :class="{ on: kind === 'ORG' }" @click="kind = 'ORG'">{{ t("graphPage.teamOrg") }}</button>
        <button type="button" :class="{ on: kind === 'PROJECT' }" @click="kind = 'PROJECT'">{{ t("graphPage.teamProject") }}</button>
      </div>
      <label>
        <span>{{ t("graphPage.teamName") }}</span>
        <input v-model="name" required maxlength="160" :placeholder="t('graphPage.teamNamePlaceholder')" autofocus />
      </label>
      <div class="team-two">
        <label>
          <span>{{ t("graphPage.teamParent") }}</span>
          <input v-model="parent" list="team-orgs" maxlength="160" :placeholder="t('graphPage.teamParentPlaceholder')" />
          <datalist id="team-orgs"><option v-for="o in orgNames" :key="o" :value="o" /></datalist>
        </label>
        <label>
          <span>{{ t("graphPage.teamLocation") }}</span>
          <input v-model="location" list="team-locs" maxlength="120" :placeholder="t('graphPage.teamLocationPlaceholder')" />
          <datalist id="team-locs"><option v-for="l in locNames" :key="l" :value="l" /></datalist>
        </label>
      </div>
      <div class="team-two">
        <label>
          <span>{{ t("graphPage.teamLeads") }}</span>
          <input v-model="leads" maxlength="400" :placeholder="t('graphPage.teamLeadsPlaceholder')" />
        </label>
        <label>
          <span>{{ t("graphPage.teamManager") }}</span>
          <input v-model="manager" list="team-people" maxlength="160" :placeholder="t('graphPage.teamManagerPlaceholder')" />
          <datalist id="team-people"><option v-for="p in peopleNames" :key="p" :value="p" /></datalist>
        </label>
      </div>
      <label>
        <span>{{ t("graphPage.teamMembers") }}</span>
        <textarea v-model="members" rows="3" :placeholder="t('graphPage.teamMembersPlaceholder')" />
      </label>
      <label class="team-check">
        <input v-model="includeMe" type="checkbox" />
        <span>{{ t("graphPage.teamIncludeMe") }}</span>
      </label>
      <label>
        <span>{{ t("graphPage.teamProjects") }}</span>
        <input v-model="projects" maxlength="400" />
      </label>
      <p v-if="issue" role="alert" class="notice">{{ issue }}</p>
      <div class="team-foot">
        <button type="button" class="plain-action" @click="emit('close')">{{ t("common.cancel") }}</button>
        <button type="submit" class="action-button" :disabled="busy || !name.trim()">
          {{ t("graphPage.teamCreateBtn") }}
        </button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.team-veil {
  position: fixed;
  inset: 0;
  z-index: 30;
  background: light-dark(#00000044, #00000077);
  backdrop-filter: blur(4px);
  display: grid;
  place-items: center;
  padding: 20px;
}
.team-sheet {
  width: min(560px, 100%);
  max-height: calc(100vh - 80px);
  overflow-y: auto;
  background: var(--panel, light-dark(#ffffff, #171719));
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 20px 22px;
  display: grid;
  gap: 12px;
  box-shadow: 0 20px 60px light-dark(#00000028, #00000099);
}
.team-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.team-head h2 {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 16px;
  font-weight: 580;
}
.kind-switch {
  display: flex;
  gap: 6px;
}
.kind-switch button {
  flex: 1;
  padding: 8px 10px;
  border-radius: 8px;
  border: 1px solid var(--line);
  font-size: 13px;
  color: var(--muted);
}
.kind-switch button.on {
  background: light-dark(#efeff1, #2a2a2e);
  border-color: light-dark(#9a9aa2, #6f6f76);
  color: inherit;
  font-weight: 540;
}
.team-two {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
@media (max-width: 560px) {
  .team-two { grid-template-columns: 1fr; }
}
label {
  display: grid;
  gap: 5px;
  font-size: 12.5px;
}
label > span {
  color: var(--muted);
}
input:not([type="checkbox"]),
textarea {
  width: 100%;
  background: light-dark(#ffffff, #111113);
  border: 1px solid var(--line);
  border-radius: 8px;
  padding: 8px 10px;
  color: inherit;
  font: inherit;
  font-size: 13.5px;
}
textarea {
  resize: vertical;
  min-height: 70px;
}
.team-check {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
}
.team-check > span {
  color: inherit;
}
.team-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 4px;
}
</style>
