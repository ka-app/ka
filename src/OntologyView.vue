<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { BookOpen, ChevronRight, ArrowUpRight } from "@lucide/vue";
import RenameEntity from "./RenameEntity.vue";
import { t } from "./i18n";
type Concept = { id: string; kind: string; label: string };
type Link = {
  source: string;
  target: string;
  kind: string;
  count: number;
  proofs: { item: string; cid: number; text: string }[];
};
const props = defineProps<{
  nodes: Concept[];
  edges: Link[];
  types: Record<string, [string, string]>;
  verbs: Record<string, string>;
  session: string;
  space: string;
}>();
const emit = defineEmits<{ source: [string, number]; graph: [string]; changed: []; page: [string] }>();
const renamable = ["PER", "NAME", "ORG", "PROJECT", "LOC", "TERM", "ROLE", "EVENT", "METHOD"];
// Après un renommage, la case change d'identifiant : on resélectionne le nom gardé.
const follow = ref("");
const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const groups = computed(() => [
  { name: t("ontology.groupSources"), types: ["DOC"] },
  { name: t("ontology.groupActors"), types: ["PER", "ORG", "SPEAKER"] },
  { name: t("ontology.groupContext"), types: ["PROJECT", "LOC", "TERM", "NAME"] },
  { name: t("ontology.groupMarkers"), types: ["ROLE", "DATE", "MONEY", "CONTACT", "EVENT", "METHOD"] },
]);
const definitionKeys = ["DOC", "PER", "ORG", "SPEAKER", "PROJECT", "LOC", "TERM", "NAME", "ROLE", "DATE", "MONEY", "CONTACT", "EVENT", "METHOD"] as const;
const definition = (k: string) => ((definitionKeys as readonly string[]).includes(k) ? t(`ontology.def_${k as (typeof definitionKeys)[number]}`) : "");
const schemaKeys = ["mentions", "holds", "uses", "works", "collaborates", "contributes", "based"] as const;
type SchemaKey = (typeof schemaKeys)[number];
const schema = computed<Record<string, [string, string, string]>>(() =>
  Object.fromEntries(
    schemaKeys.map((k: SchemaKey) => [k, [t(`ontology.${k}_subject`), t(`ontology.${k}_object`), t(`ontology.${k}_inverse`)]]),
  ),
);
const fallbackSchema = computed((): [string, string, string] => [t("ontology.entity"), t("ontology.entity"), t("ontology.linkedTo")]);
const mode = ref("classes"),
  kind = ref("PER"),
  relation = ref("mentions"),
  filter = ref(""),
  subject = ref("");
const index = computed(() => new Map(props.nodes.map((n) => [n.id, n])));
const instances = computed(() =>
  props.nodes.filter(
    (n) =>
      n.kind === kind.value &&
      n.label
        .toLocaleLowerCase()
        .includes(filter.value.trim().toLocaleLowerCase()),
  ),
);
const selected = computed(() => index.value.get(subject.value));
watch(
  () => props.nodes,
  (nodes) => {
    if (!follow.value) return;
    const found = nodes.find((n) => n.kind !== "DOC" && plain(n.label) === plain(follow.value));
    if (found) {
      kind.value = found.kind;
      subject.value = found.id;
    }
    follow.value = "";
  },
);
function renamed(name: string) {
  follow.value = name;
  emit("changed");
}
const statements = computed(() =>
  props.edges.filter((e) =>
    mode.value === "classes"
      ? subject.value &&
        (e.source === subject.value || e.target === subject.value)
      : e.kind === relation.value,
  ),
);
const visible = ref(12);
function choose(k: string) {
  if (mode.value === "classes") kind.value = k;
  else relation.value = k;
  subject.value = "";
  filter.value = "";
  visible.value = 12;
}
</script>
<template>
  <section class="catalogue">
    <header class="catalogue-intro">
      <div>
        <BookOpen aria-hidden="true" />
        <h2>{{ t("ontology.title") }}</h2>
      </div>
      <p>{{ t("ontology.intro") }}</p>
    </header>
    <div class="catalogue-layout">
      <aside v-fluid="{ items: 'section > button', selected: 'section > .chosen' }">
        <div v-fluid="{ items: 'button', selected: '.chosen' }" class="catalogue-tabs">
          <button
            :class="{ chosen: mode === 'classes' }"
            @click="
              mode = 'classes';
              visible = 12;
            "
          >
            {{ t("ontology.classes") }}</button
          ><button
            :class="{ chosen: mode === 'relations' }"
            @click="
              mode = 'relations';
              visible = 12;
            "
          >
            {{ t("graph.relations") }}
          </button>
        </div>
        <template v-if="mode === 'classes'"
          ><section v-for="g in groups" :key="g.name">
            <h3>{{ g.name }}</h3>
            <button
              v-for="k in g.types"
              :key="k"
              :class="{ chosen: kind === k }"
              @click="choose(k)"
            >
              <i :style="{ background: types[k][1] }" aria-hidden="true" />{{ types[k][0]
              }}<small>{{ nodes.filter((n) => n.kind === k).length }}</small>
            </button>
          </section></template
        >
        <section v-else>
          <h3>{{ t("ontology.properties") }}</h3>
          <button
            v-for="(v, k) in verbs"
            v-show="schema[String(k)] || edges.some((e) => e.kind === k)"
            :key="k"
            :class="{ chosen: relation === k }"
            @click="choose(String(k))"
          >
            {{ v }}<small>{{ edges.filter((e) => e.kind === k).length }}</small>
          </button>
        </section>
      </aside>
      <article>
        <template v-if="mode === 'classes'"
          ><div class="eyeline">
            {{ groups.find((g) => g.types.includes(kind))?.name }} / {{ t("ontology.class") }}
          </div>
          <h2>{{ types[kind][0] }}</h2>
          <p>{{ definition(kind) }}</p>
          <h3>{{ t("ontology.members") }}</h3>
          <input
            class="catalog-filter"
            v-model="filter"
            type="search"
            :placeholder="t('ontology.filter')"
            :aria-label="t('ontology.filter')"
            @input="visible = 12"
          />
          <div v-fluid="{ items: 'button', selected: '.chosen' }" class="instance-list">
            <button
              v-for="n in instances.slice(0, visible)"
              :key="n.id"
              :class="{ chosen: subject === n.id }"
              @click="subject = n.id"
            >
              {{ n.label }}<ChevronRight aria-hidden="true" />
            </button>
          </div>
          <p v-if="!instances.length">{{ t("ontology.noMember") }}</p>
          <button
            v-if="instances.length > visible"
            class="control"
            @click="visible += 30"
          >
            {{ t("ontology.moreMembers") }}
          </button>
          <h3 v-if="selected">{{ selected.label }}</h3>
          <RenameEntity
            v-if="selected && renamable.includes(selected.kind)"
            :session="session"
            :space="space"
            :name="selected.label"
            :kind="selected.kind"
            :others="nodes.filter((n) => n.kind === selected!.kind && n.id !== selected!.id).map((n) => n.label)"
            @renamed="renamed"
          />
          <button
            v-if="selected"
            class="source-jump"
            @click="emit('graph', selected.id)"
          >
            {{ t("ontology.locate") }} <ArrowUpRight aria-hidden="true" />
          </button>
          <button v-if="selected" class="source-jump" @click="emit('page', selected.id)">
            Ouvrir sa page <ArrowUpRight />
          </button>
        </template>
        <template v-else
          ><div class="eyeline">{{ t("ontology.relationProperty") }}</div>
          <h2>{{ verbs[relation] }}</h2>
          <dl class="schema-fields">
            <div>
              <dt>{{ t("ontology.usualSubject") }}</dt>
              <dd>{{ (schema[relation] ?? fallbackSchema)[0] }}</dd>
            </div>
            <div>
              <dt>{{ t("ontology.usualObject") }}</dt>
              <dd>{{ (schema[relation] ?? fallbackSchema)[1] }}</dd>
            </div>
            <div>
              <dt>{{ t("ontology.inverse") }}</dt>
              <dd>{{ (schema[relation] ?? fallbackSchema)[2] }}</dd>
            </div>
          </dl>
          <h3>{{ t("ontology.facts") }}</h3></template
        >
        <template v-if="mode === 'relations' || selected"
          ><p v-if="!statements.length">{{ t("ontology.noFact") }}</p>
          <details
            v-for="e in statements.slice(0, visible)"
            :key="e.source + e.kind + e.target"
            class="fact-row"
          >
            <summary>
              {{ index.get(e.source)?.label }} <em>{{ (verbs[e.kind] ?? e.kind) }}</em>
              {{ index.get(e.target)?.label }}
            </summary>
            <div v-for="p in e.proofs" :key="p.cid" class="graph-proof">
              <p>{{ p.text }}</p>
              <button
                class="source-jump"
                @click="emit('source', p.item, p.cid)"
              >
                {{ t("ontology.readSource") }} <ArrowUpRight aria-hidden="true" />
              </button>
            </div>
          </details>
          <button
            v-if="statements.length > visible"
            class="control"
            @click="visible += 30"
          >
            {{ t("ontology.moreFacts") }}
          </button></template
        >
      </article>
    </div>
  </section>
</template>
