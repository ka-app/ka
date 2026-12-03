// Les relations et les faits qui attendent un oui ou un non : la même liste sur l'accueil et dans « À trancher ».
import { verb, type GraphEdge, type GraphNode } from "./relations";
import { LINK_CHOICES, type Suggestion } from "./entity";
import { t, serverText } from "./i18n";

type Fact = {
  id: number;
  item: string;
  title: string;
  kind: string;
  review: string;
  quote: string;
  cid: number | null;
  fields: Record<string, string | null | undefined>;
};
export type Row = {
  key: string;
  type: "lien" | "fait" | "rapprochement";
  heading: string;
  claim: string;
  quote: string;
  source?: { item: string; cid: number };
  /** Les deux entités d'une relation ou d'un rapprochement, pour ouvrir leur page. */
  ends?: { id: string; label: string }[];
  /** Pour un rapprochement : la relation choisie avant d'accepter. */
  choice?: { value: string; options: string[] };
  /** « confirmé » accepte, « rejeté » écarte, « proposé » annule la dernière décision. */
  send: (state: string) => Promise<unknown>;
};
type Api = <T>(op: string, args?: Record<string, unknown>) => Promise<T>;
type Graph = { nodes: GraphNode[]; edges: GraphEdge[] };

/** La phrase du passage qui parle des deux noms, plutôt que tout un vocal. */
function excerpt(text: string, names: string[]) {
  const sentences = text.split(/(?<=[.!?])\s+/);
  const has = (s: string, n: string) => s.toLocaleLowerCase().includes(n.toLocaleLowerCase());
  const best =
    sentences.find((s) => names.every((n) => has(s, n))) ?? sentences.find((s) => names.some((n) => has(s, n))) ?? text;
  return best.length > 320 ? best.slice(0, 320) + "…" : best;
}

/** `known` évite de relire le graphe quand l'appelant le lit déjà. */
export async function pendingRows(api: Api, known?: Promise<Graph>): Promise<Row[]> {
  const [facts, graph] = await Promise.all([api<Fact[]>("facts"), known ?? api<Graph>("graph")]);
  const label = (id: string) => graph.nodes.find((n) => n.id === id)?.label ?? id;
  const links: Row[] = graph.edges
    .filter((e) => e.status === "proposé")
    .map((e) => ({
      key: ["lien", e.source, e.kind, e.target].join("|"),
      type: "lien",
      heading: t("data.reviewLink"),
      claim: `${label(e.source)} ${verb(e.kind)} ${label(e.target)}`,
      quote: e.proofs[0] ? excerpt(e.proofs[0].text, [label(e.source), label(e.target)]) : "",
      source: e.proofs[0],
      ends: [e.source, e.target].map((id) => ({ id, label: label(id) })),
      send: (state) => api("link_review", { source: e.source, target: e.target, kind: e.kind, state }),
    }));
  const proposed: Row[] = facts
    .filter((f) => f.review === "proposé")
    .map((f) => ({
      key: "fait|" + f.id,
      type: "fait",
      heading: t(f.kind === "engagement" ? "data.reviewCommitment" : f.kind === "tarif" ? "data.reviewPrice" : "data.reviewDecision"),
      claim: [f.kind === "engagement" ? f.fields.actor : f.fields.subject, f.fields.value].filter(Boolean).join(" : "),
      quote: f.quote,
      source: f.cid ? { item: f.item, cid: f.cid } : undefined,
      send: (state) => api("fact_review", { id: f.id, review: state, fields: f.fields }),
    }));
  return [...proposed, ...links];
}

/** Les rapprochements suggérés, sous la même forme que les relations à trancher. */
export async function suggestionRows(api: Api): Promise<Row[]> {
  const list = await api<Suggestion[]>("entity_suggestions", { limit: 80 });
  return list.map((s) => {
    const choice = { value: s.kind, options: [s.kind, ...LINK_CHOICES.filter((k) => k !== s.kind)] };
    let done: { state: string; kind: string } | undefined;
    const name = (n: Suggestion["sourceNode"], id: string) => n?.label ?? id;
    return {
      key: ["rapprochement", s.source, s.target].join("|"),
      type: "rapprochement",
      heading: serverText(s.reason),
      claim: t("data.pairAnd", { a: name(s.sourceNode, s.source), b: name(s.targetNode, s.target) }),
      quote: "",
      ends: [
        { id: s.source, label: name(s.sourceNode, s.source) },
        { id: s.target, label: name(s.targetNode, s.target) },
      ],
      choice,
      send: async (state) => {
        if (state === "proposé") {
          // Annuler : un lien accepté disparaît, un refus est oublié.
          if (done?.state === "confirmé") await api("link_review", { source: s.source, target: s.target, kind: done.kind, state: "proposé" });
          else await api("entity_suggest_decide", { source: s.source, target: s.target, undo: true });
          done = undefined;
          return;
        }
        const accept = state === "confirmé";
        await api("entity_suggest_decide", { source: s.source, target: s.target, kind: choice.value, accept });
        done = { state, kind: choice.value };
      },
    } satisfies Row;
  });
}
