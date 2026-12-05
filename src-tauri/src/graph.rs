use crate::vault::{Result, Vault, normalize};
use regex::Regex;
use rusqlite::params;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

#[derive(Serialize, Clone)]
pub(crate) struct Node {
    pub id: String,
    pub label: String,
    pub kind: String,
    /// Importance dans le graphe (PageRank), entre 0 et 1 : la carte s'en sert pour la taille et les noms affichés.
    pub rank: f64,
}
#[derive(Serialize, Clone)]
pub(crate) struct Proof {
    pub item: String,
    pub cid: i64,
    pub text: String,
    pub page: u32,
    pub start: f64,
}
#[derive(Serialize, Clone)]
pub(crate) struct Edge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub count: usize,
    pub proofs: Vec<Proof>,
    /// "proposé" (lu dans un texte), "confirmé" ou "ajouté" par l'utilisateur ; vide pour un simple repérage.
    pub status: String,
}

#[derive(Default, Clone)]
pub(crate) struct Graph {
    pub nodes: BTreeMap<String, Node>,
    pub edges: BTreeMap<(String, String, String), Edge>,
    /// Les noms réunis par la personne : voir people.rs.
    pub aliases: HashMap<String, (String, String)>,
}

struct Chunk {
    item: String,
    cid: i64,
    text: String,
    page: u32,
    start: f64,
}
impl Graph {
    fn node(&mut self, id: String, label: &str, kind: &str) -> String {
        self.nodes.entry(id.clone()).or_insert_with(|| Node {
            id: id.clone(),
            label: label.to_owned(),
            kind: kind.to_owned(),
            rank: 0.0,
        });
        id
    }
    fn term(&mut self, label: &str, kind: &str, chunk: &Chunk) -> String {
        let (label, kind) = match self.aliases.get(&normalize(label)).filter(|_| kind != "SPEAKER") {
            Some((canonical, label)) => (canonical.clone(), label.clone()),
            None => (label.to_owned(), kind.to_owned()),
        };
        let (label, kind) = (label.as_str(), kind.as_str());
        let id = if kind == "SPEAKER" {
            format!("speaker:{}:{}", chunk.item, normalize(label))
        } else {
            format!("{kind}:{}", normalize(label))
        };
        self.node(id, label, kind)
    }
    fn link(&mut self, source: &str, target: &str, kind: &str, chunk: &Chunk) {
        if source == target {
            return;
        }
        let edge = self
            .edges
            .entry((source.into(), target.into(), kind.into()))
            .or_insert_with(|| Edge {
                source: source.into(),
                target: target.into(),
                kind: kind.into(),
                count: 0,
                proofs: Vec::new(),
                status: if kind == "mentions" || kind == "together" { String::new() } else { "proposé".into() },
            });
        edge.count += 1;
        if edge.proofs.len() < 6 && !edge.proofs.iter().any(|p| p.cid == chunk.cid) {
            edge.proofs.push(Proof {
                item: chunk.item.clone(),
                cid: chunk.cid,
                text: chunk.text.clone(),
                page: chunk.page,
                start: chunk.start,
            });
        }
    }
}
static NAME: &str = r"[\p{Lu}\d][\p{L}\d’'-]*(?:[ \t]+[\p{Lu}][\p{L}\d’'-]*){0,3}";
static PROJECT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\b(?i:projet)\s+({NAME})")).unwrap());
static TECH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[\p{Lu}][\p{Ll}\d]+[\p{Lu}][\p{L}\d]*\b").unwrap());
    // Règles explicites de hiérarchie, d'appartenance et d'historique.
    static RELATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"^(?P<project>(?i:le projet|projet)\s+)?(?P<left>{NAME}|(?i:je|nous))\s+(?P<verb>(?i:utilise|utilisent|utilisons|travaille chez|travaillent chez|travaille pour|travaillent pour|bosse chez|bossent chez|bosse pour|bossent pour|fait partie de|font partie de|fait partie d['’]|est membre de|sont membres de|a rejoint|rejoint|travaille avec|travaillent avec|collabore avec|collaborent avec|bosse avec|bossent avec|parle avec|parlent avec|échange avec|échangent avec|participe au projet|participent au projet|gère|gèrent|encadre|encadrent|manage|managent|supervise|supervisent|dirige|dirigent|pilote|pilotent|s['’]occupe de|s['’]occupent de|reporte à|reportent à|dépend de|dépendent de|rend compte à|rendent compte à|est rattaché à|est rattachée à|sont rattachés à|remplace|remplacent|est basé à|est basée à|habite à|vit à|réside à))\s*(?P<object_project>(?i:le projet|l['’]équipe de|la société|l['’]entreprise)\s+)?(?P<right>{NAME})(?:\s+(?i:et)\s+(?P<other>{NAME}))?(?:\s*[,.:!;]|\s+(?i:pour|depuis|dans|avec|pendant|à|au|aux|en|sur|comme|lors|chez|jusqu)\b|\s*$)"
        )).unwrap()
    });
static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
    r"(?P<left>{NAME})\s+(?i:est)\s+(?i:le |la |l[’']|un |une )?(?P<role>(?i:responsable|manager|chef de projet|cheffe de projet|chef|cheffe|supérieur|supérieure|patron|patronne|référent|référente|adjoint|adjointe|client|cliente|fournisseur|partenaire|directeur|directrice|avocat|avocate))\s+(?i:du |de la |de l[’']|de |d[’'])(?P<kind>(?i:dossier |projet |société |cabinet |équipe |l['’]équipe ))?(?P<right>{NAME})"
)).unwrap()
});
static FIRST_PERSON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?i:j[’']utilise)\s+").unwrap());
/// Un seul mot courant (« Elle », « Lundi », « Merci ») capturé par les règles à la place d'un nom.
fn not_a_name(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.len() == 1 && crate::names::COMMON.contains(&format!(" {} ", normalize(words[0])))
}
fn known_people(ids: &HashSet<String>, nodes: &BTreeMap<String, Node>) -> Vec<String> {
    ids.iter().filter_map(|id| nodes.get(id)).filter(|n| n.kind == "PER").map(|n| n.label.clone()).collect()
}
fn fallback_type<'a>(name: &str, known: &'a HashMap<String, String>, default: &'a str) -> &'a str {
    known
        .get(&normalize(name))
        .map(String::as_str)
        .unwrap_or(default)
}
fn facts(
    g: &mut Graph,
    c: &Chunk,
    mentions: &[(String, String)],
    manual: Option<&HashMap<String, String>>,
) {
    let mut known: HashMap<String, String> = mentions
        .iter()
        .map(|(n, k)| (normalize(n), k.clone()))
        .collect();
    let mut terms: BTreeMap<String, String> = mentions
        .iter()
        .map(|(n, k)| (n.clone(), k.clone()))
        .collect();
    for cap in PROJECT.captures_iter(&c.text) {
        terms.insert(cap[1].to_owned(), "PROJECT".into());
    }
    for cap in TECH.find_iter(&c.text) {
        terms
            .entry(cap.as_str().to_string())
            .and_modify(|t| {
                if t != "PROJECT" {
                    *t = "TERM".into()
                }
            })
            .or_insert("TERM".into());
    }
    // Rôles, dates, montants et contacts : un rôle pris pour une organisation redevient un rôle.
    let mut basics = crate::basics::spans(&c.text);
    if let Some(tags) = manual {
        crate::basics::add_manual(&c.text, &mut basics, &terms, tags);
    }
    let is_ignored = |name: &str| {
        manual
            .and_then(|tags| tags.get(&normalize(name)))
            .is_some_and(|l| l == "NONE")
    };
    terms.retain(|name, _| !is_ignored(name));
    basics.retain(|span| !is_ignored(&span.label));
    for span in &basics {
        let wanted = normalize(&span.label);
        terms.retain(|name, kind| {
            let n = normalize(name);
            n != wanted && !(span.kind == "ROLE" && kind == "ORG" && format!(" {wanted} ").contains(&format!(" {n} ")))
        });
    }
    for (name, kind) in &mut terms {
        if let Some(label) = manual.and_then(|tags| tags.get(&normalize(name))) {
            *kind = label.clone();
        }
    }
    for (name, kind) in &terms {
        known.insert(normalize(name), kind.clone());
    }
    let mut ids = HashSet::new();
    for clause in c.text.split_inclusive(['.', '!', '?', ';', '\n']) {
        if clause.trim_end().ends_with('?') {
            continue;
        }
        let stripped = FIRST_PERSON.replace(clause.trim(), "Je utilise ");
        let Some(m) = RELATION.captures(&stripped) else {
            continue;
        };
        let left = &m["left"];
        // « Elle collabore avec… » : un pronom ou un mot courant en tête de phrase n'est pas un nom.
        if !left.eq_ignore_ascii_case("je") && !left.eq_ignore_ascii_case("nous") && (not_a_name(left) || is_ignored(left)) {
            continue;
        }
        let norm_verb = normalize(&m["verb"]).replace('’', "'");
        let (kind, right_type) = match norm_verb.as_str() {
            "utilise" | "utilisent" | "utilisons" => ("uses", "TERM"),
            "travaille chez" | "travaillent chez" | "travaille pour" | "travaillent pour"
            | "bosse chez" | "bossent chez" | "bosse pour" | "bossent pour"
            | "a rejoint" | "rejoint" => ("works", "ORG"),
            "fait partie de" | "font partie de" | "fait partie d'" => ("part_of", "ORG"),
            "est membre de" | "sont membres de" => ("member_of", "ORG"),
            "collabore avec" | "collaborent avec" | "travaille avec" | "travaillent avec"
            | "bosse avec" | "bossent avec" | "parle avec" | "parlent avec"
            | "echange avec" | "echangent avec" => ("collaborates", "PER"),
            "participe au projet" | "participent au projet" => ("contributes", "PROJECT"),
            "pilote" | "pilotent" => ("pilote", "ORG"),
            "gere" | "gerent" | "encadre" | "encadrent" | "manage" | "managent"
            | "supervise" | "supervisent" | "dirige" | "dirigent"
            | "s'occupe de" | "s'occupent de" => ("responsable", "NAME"),
            "reporte a" | "reportent a" | "depend de" | "dependent de"
            | "rend compte a" | "rendent compte a"
            | "est rattache a" | "est rattachee a" | "sont rattaches a" => ("reporte à", "PER"),
            "remplace" | "remplacent" => ("remplace", "PER"),
            _ => ("based", "LOC"),
        };
        let a = if left.eq_ignore_ascii_case("je") || left.eq_ignore_ascii_case("nous") {
            g.term(
                if left.eq_ignore_ascii_case("je") {
                    "Je"
                } else {
                    "Nous"
                },
                "SPEAKER",
                c,
            )
        } else {
            g.term(
                left,
                if let Some(label) = manual.and_then(|tags| tags.get(&normalize(left))) {
                    label
                } else if m.name("project").is_some() {
                    "PROJECT"
                } else {
                    fallback_type(left, &known, "NAME")
                },
                c,
            )
        };
        ids.insert(a.clone());
        let obj_kind = m.name("object_project").map(|k| normalize(k.as_str()).replace('’', "'"));
        for right in [m.name("right"), m.name("other")]
            .into_iter()
            .flatten()
            .map(|x| x.as_str())
            .filter(|x| !not_a_name(x) && !is_ignored(x))
        {
            let b = g.term(
                right,
                if let Some(label) = manual.and_then(|tags| tags.get(&normalize(right))) {
                    label
                } else if obj_kind.as_deref().is_some_and(|k| k.contains("projet")) {
                    "PROJECT"
                } else if obj_kind.as_deref().is_some_and(|k| k.contains("societe") || k.contains("entreprise")) {
                    "ORG"
                } else if obj_kind.as_deref().is_some_and(|k| k.contains("equipe")) {
                    "PER"
                } else {
                    fallback_type(right, &known, right_type)
                },
                c,
            );
            ids.insert(b.clone());
            g.link(&a, &b, kind, c);
        }
    }
    for clause in c.text.split_inclusive(['.', '!', '?', ';', '\n']) {
        if clause.trim_end().ends_with('?') {
            continue;
        }
        for m in ROLE.captures_iter(clause) {
            let tag = |name: &str| manual.and_then(|tags| tags.get(&normalize(name))).cloned();
            let (left, right) = (&m["left"], &m["right"]);
            if not_a_name(left) || not_a_name(right) || is_ignored(left) || is_ignored(right) {
                continue;
            }
            let kind_word = m.name("kind").map(|k| normalize(k.as_str())).unwrap_or_default();
            let project = kind_word.contains("dossier") || kind_word.contains("projet");
            let role_norm = normalize(&m["role"]);
            let role_kind = match role_norm.as_str() {
                "manager" | "chef" | "cheffe" | "superieur" | "superieure" | "patron" | "patronne" | "referent" | "referente" => "responsable",
                _ => role_norm.as_str(),
            };
            let a = g.term(left, &tag(left).unwrap_or_else(|| fallback_type(left, &known, "PER").to_string()), c);
            let b = g.term(right, &tag(right).unwrap_or_else(|| if project { "PROJECT".into() } else { fallback_type(right, &known, "NAME").to_string() }), c);
            g.link(&a, &b, role_kind, c);
            ids.insert(a);
            ids.insert(b);
        }
    }
    for (name, kind) in terms {
        ids.insert(g.term(&name, &kind, c));
    }
    let basic: Vec<String> = basics
        .iter()
        .map(|span| {
            // Un type choisi à la main l'emporte.
            let kind = manual.and_then(|tags| tags.get(&normalize(&span.label))).map_or(span.kind, String::as_str);
            let id = g.node(format!("{kind}:{}", crate::basics::key(kind, &span.label)), &span.label, kind);
            ids.insert(id.clone());
            id
        })
        .collect();
    let people: Vec<String> = known_people(&ids, &g.nodes);
    for (person, role) in crate::basics::holders(&c.text, &basics, &people) {
        let who = format!("PER:{}", normalize(&person));
        if basic[role].starts_with("ROLE:") {
            g.link(&who, &basic[role], "holds", c);
        }
    }
    // Une date, un montant ou un contact se rattache aux noms de sa propre phrase, s'il y en a peu.
    for sentence in crate::basics::sentences(&c.text) {
        let said = normalize(&c.text[sentence.clone()]);
        let named: Vec<String> = ids
            .iter()
            .filter(|id| ["PER:", "ORG:", "PROJECT:"].iter().any(|p| id.starts_with(p)))
            .filter(|id| g.nodes.get(*id).is_some_and(|n| said.contains(&normalize(&n.label))))
            .cloned()
            .collect();
        if named.len() > 3 {
            continue;
        }
        for (span, id) in basics.iter().zip(&basic) {
            if span.kind != "ROLE" && sentence.contains(&span.at.start) {
                for name in &named {
                    g.link(name, id, "together", c);
                }
            }
        }
    }
    // « Cités ensemble » : dans une même phrase seulement (évite de relier deux personnes évoquées
    // sur deux sujets différents dans un même vocal). Une phrase qui énumère trop de noms est ignorée.
    for sentence in crate::basics::sentences(&c.text) {
        let said = normalize(&c.text[sentence]);
        let mut together: Vec<&String> = ids
            .iter()
            .filter(|id| ["PER:", "ORG:", "PROJECT:", "LOC:"].iter().any(|p| id.starts_with(p)))
            .filter(|id| g.nodes.get(*id).is_some_and(|n| said.contains(&normalize(&n.label))))
            .collect();
        together.sort();
        if together.len() <= 5 {
            for (i, a) in together.iter().enumerate() {
                for b in &together[i + 1..] {
                    g.link(a, b, "together", c);
                }
            }
        }
    }
    for id in ids {
        g.link(&format!("doc:{}", c.item), &id, "mentions", c);
    }
}
/// Les types entre lesquels le modèle d'entités hésite pour un même nom.
const SAME_NAME: [&str; 6] = ["PER", "ORG", "LOC", "PROJECT", "TERM", "NAME"];

/// Un nom écrit pareil ne fait qu'une case, même repéré une fois comme personne et une autre comme organisation.
/// Deux types choisis à la main restent séparés : c'est une décision. Renvoie l'ancienne case vers la case gardée.
fn unify(v: &Vault, domain: &str, graph: &mut Graph) -> Result<HashMap<String, String>> {
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for node in graph.nodes.values().filter(|n| SAME_NAME.contains(&n.kind.as_str())) {
        by_name.entry(normalize(&node.label)).or_default().push(node.id.clone());
    }
    by_name.retain(|_, ids| ids.len() > 1);
    let mut moved = HashMap::new();
    if by_name.is_empty() { return Ok(moved); }
    let mut q = v.db.prepare("SELECT a.norm,a.label FROM annotations a JOIN items i ON i.id=a.item LEFT JOIN space_domain d ON d.id=i.space_id WHERE ifnull(d.domain,'')=?1")?;
    let mut chosen: HashMap<String, HashSet<String>> = HashMap::new();
    for row in q.query_map([domain], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (name, kind) = row?;
        chosen.entry(name).or_default().insert(kind);
    }
    let mut cited: HashMap<&str, usize> = HashMap::new();
    for edge in graph.edges.values().filter(|e| e.kind == "mentions") {
        *cited.entry(edge.target.as_str()).or_default() += edge.count;
    }
    for (name, ids) in &by_name {
        let manual = chosen.get(name);
        if manual.is_some_and(|kinds| kinds.len() > 1) { continue; }
        // Le type choisi à la main, sinon le plus cité ; « nom cité » cède toujours à un vrai type.
        let rank = |id: &String| {
            let kind = &graph.nodes[id].kind;
            (manual.is_some_and(|m| m.contains(kind)), kind != "NAME", cited.get(id.as_str()).copied().unwrap_or(0),
                SAME_NAME.len() - SAME_NAME.iter().position(|k| k == kind).unwrap_or(0))
        };
        let Some(kept) = ids.iter().max_by_key(|id| rank(id)) else { continue };
        for id in ids.iter().filter(|id| *id != kept) { moved.insert(id.clone(), kept.clone()); }
    }
    for id in moved.keys() { graph.nodes.remove(id); }
    for (key, mut edge) in std::mem::take(&mut graph.edges) {
        let source = moved.get(&key.0).cloned().unwrap_or(key.0);
        let target = moved.get(&key.1).cloned().unwrap_or(key.1);
        if source == target { continue; }
        edge.source = source.clone();
        edge.target = target.clone();
        match graph.edges.entry((source, target, key.2)) {
            std::collections::btree_map::Entry::Vacant(slot) => { slot.insert(edge); }
            std::collections::btree_map::Entry::Occupied(mut slot) => {
                let kept = slot.get_mut();
                kept.count += edge.count;
                for proof in edge.proofs {
                    if kept.proofs.len() < 6 && !kept.proofs.iter().any(|p| p.cid == proof.cid) { kept.proofs.push(proof); }
                }
            }
        }
    }
    Ok(moved)
}

#[cfg(test)]
pub fn snapshot(v: &Vault) -> Result<Value> {
    scoped(v, None)
}
pub fn scoped(v: &Vault, space: Option<&str>) -> Result<Value> {
    let mut graph = build(v, space)?;
    crate::entities::rank(&mut graph);
    Ok(json!({"nodes":graph.nodes.values().collect::<Vec<_>>(),"edges":graph.edges.values().collect::<Vec<_>>()}))
}

/// Le dernier graphe construit, tant que rien n'a été écrit dans le coffre : l'accueil, la carte, la page
/// d'entité et la liste à trancher le redemandent souvent à la suite, et le relire coûte cher sur un gros coffre.
static LAST: std::sync::Mutex<Option<((String, String, Option<String>, u64), Graph)>> = std::sync::Mutex::new(None);

/// Le graphe d'un périmètre, avec les décisions de l'utilisateur appliquées.
pub(crate) fn build(v: &Vault, space: Option<&str>) -> Result<Graph> {
    // Toute écriture passe par cette connexion : son compteur de changements suffit à savoir si le graphe a vieilli.
    let key = (v.dir.to_string_lossy().into_owned(), v.session.clone(), space.map(str::to_owned), v.db.total_changes());
    if let Ok(last) = LAST.lock() {
        if let Some((k, graph)) = last.as_ref().filter(|(k, _)| *k == key) {
            let _ = k;
            return Ok(graph.clone());
        }
    }
    let graph = read(v, space)?;
    if let Ok(mut last) = LAST.lock() {
        *last = Some((key, graph.clone()));
    }
    Ok(graph)
}

fn ensure_extra_tables(db: &rusqlite::Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS graph_nodes(domain TEXT NOT NULL, id TEXT NOT NULL, label TEXT NOT NULL, kind TEXT NOT NULL, PRIMARY KEY(domain, id));
         CREATE TABLE IF NOT EXISTS graph_hidden_nodes(domain TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY(domain, id));",
    )?;
    Ok(())
}

/// Vérifie qu'une entité détectée apparaît bien comme mot entier dans le passage (évite les sous-mots coupés comme « At » dans « Atos »).
fn appears_as_whole_word(text: &str, name: &str) -> bool {
    let n_text = normalize(text);
    let n_name = normalize(name);
    if n_name.is_empty() {
        return false;
    }
    let bytes = n_text.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut from = 0;
    while let Some(pos) = n_text[from..].find(&n_name) {
        let start = from + pos;
        let end = start + n_name.len();
        let left_ok = start == 0 || !is_word(bytes[start - 1]);
        let right_ok = end == bytes.len() || !is_word(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        from = start + 1;
    }
    false
}

fn read(v: &Vault, space: Option<&str>) -> Result<Graph> {
    ensure_extra_tables(&v.db)?;
    let domain = crate::spaces::domain(v, space)?;
    let mut graph = Graph { aliases: crate::people::aliases(v, &domain)?, ..Graph::default() };
    let mut docs = v.db.prepare(&format!(
        "SELECT i.id,i.title FROM items i WHERE {} ORDER BY i.id DESC",
        crate::vault::visible(1)
    ))?;
    let docs = docs
        .query_map([space], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name) in docs {
        graph.node(format!("doc:{id}"), &name, "DOC");
        collect_facts(v, &mut graph, &id)?;
    }
    // Nœuds ajoutés explicitement (ex. « Moi », équipes, membres ajoutés en lot).
    let mut nq = v.db.prepare("SELECT id,label,kind FROM graph_nodes WHERE domain=?1")?;
    let extra_nodes = nq
        .query_map([&domain], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (mut id, mut label, mut kind) in extra_nodes {
        if let Some((canonical, canon_kind)) = graph.aliases.get(&normalize(&label)) {
            label = canonical.clone();
            kind = canon_kind.clone();
            id = format!("{kind}:{}", normalize(&label));
        }
        graph.node(id, &label, &kind);
    }
    let moved = unify(v, &domain, &mut graph)?;
    // Les corrections de liens de l'utilisateur survivent à la réindexation et restent de leur côté des cloisons.
    let mut q = v.db.prepare("SELECT source,target,kind,state FROM graph_links WHERE domain=?1")?;
    let mut rows = q.query([&domain])?;
    while let Some(r) = rows.next()? {
        let mut key: (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        // Une décision prise sous un ancien nom suit le nom gardé.
        for end in [&mut key.0, &mut key.1] {
            if let Some((_, name)) = end.split_once(':') {
                if let Some((canonical, label)) = graph.aliases.get(name) { *end = format!("{label}:{}", normalize(canonical)); }
            }
        }
        // Une correction faite sur une case réunie depuis suit la case gardée.
        if let Some(kept) = moved.get(&key.0) { key.0 = kept.clone(); }
        if let Some(kept) = moved.get(&key.1) { key.1 = kept.clone(); }
        let state: String = r.get(3)?;
        match state.as_str() {
            "rejeté" => {
                graph.edges.remove(&key);
                if key.2 == "together" {
                    graph.edges.remove(&(key.1.clone(), key.0.clone(), key.2.clone()));
                }
            }
            _ => {
                if let Some(edge) = graph.edges.get_mut(&key) {
                    edge.status = state;
                } else if graph.nodes.contains_key(&key.0) && graph.nodes.contains_key(&key.1) {
                    graph.edges.insert(key.clone(), Edge { source: key.0, target: key.1, kind: key.2, count: 0, proofs: Vec::new(), status: state });
                }
            }
        }
    }
    // Nœuds masqués par l'utilisateur (« Pas une entité / Masquer du graphe »).
    let mut hq = v.db.prepare("SELECT id FROM graph_hidden_nodes WHERE domain=?1")?;
    let hidden: HashSet<String> = hq
        .query_map([&domain], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    if !hidden.is_empty() {
        let mut hidden_ids = hidden.clone();
        for id in &hidden {
            if let Some(kept) = moved.get(id) {
                hidden_ids.insert(kept.clone());
            }
        }
        graph.nodes.retain(|id, _| !hidden_ids.contains(id));
        graph.edges.retain(|_, e| !hidden_ids.contains(&e.source) && !hidden_ids.contains(&e.target));
    }
    // Le pointillé ne double pas une relation déjà écrite.
    let related: HashSet<(String, String)> = graph
        .edges
        .values()
        .filter(|e| e.kind != "together" && e.kind != "mentions")
        .flat_map(|e| [(e.source.clone(), e.target.clone()), (e.target.clone(), e.source.clone())])
        .collect();
    graph.edges.retain(|_, e| e.kind != "together" || !related.contains(&(e.source.clone(), e.target.clone())));
    Ok(graph)
}

pub fn hide_node(v: &mut Vault, space: Option<&str>, id: &str) -> Result<Value> {
    ensure_extra_tables(&v.db)?;
    let domain = crate::spaces::domain(v, space)?;
    let id = id.trim();
    if id.is_empty() || id.starts_with("doc:") {
        return Err("Nœud invalide.".into());
    }
    v.db.execute("INSERT OR REPLACE INTO graph_hidden_nodes VALUES(?1,?2)", params![domain, id])?;
    v.db.execute("DELETE FROM graph_nodes WHERE domain=?1 AND id=?2", params![domain, id])?;
    // Si le nom figure comme mention dans des documents du périmètre, on le marque aussi « NONE ».
    if let Some((_, norm_name)) = id.split_once(':') {
        let items: Vec<(String, String)> = {
            let mut q = v.db.prepare(
                "SELECT DISTINCT c.item, m.name FROM chunks c JOIN mentions m ON m.chunk=c.id JOIN items i ON i.id=c.item LEFT JOIN space_domain d ON d.id=i.space_id WHERE ifnull(d.domain,'')=?1 AND m.norm=?2",
            )?;
            let rows = q
                .query_map(params![domain, norm_name], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            rows
        };
        let tx = v.db.transaction()?;
        for (item_id, raw_name) in items {
            let _ = crate::voice::classify(&tx, &item_id, Some((&raw_name, "NONE")));
        }
        tx.commit()?;
    }
    Ok(Value::Null)
}

pub fn review_link(v: &Vault, space: Option<&str>, a: &Value) -> Result<Value> {
    let (source, target) = (crate::arg(a, "source")?, crate::arg(a, "target")?);
    let kind = crate::arg(a, "kind")?.trim();
    let state = crate::arg(a, "state")?;
    if source == target || kind.is_empty() || kind.chars().count() > 60 || !["confirmé", "rejeté", "ajouté", "proposé"].contains(&state) {
        return Err("Lien invalide.".into());
    }
    let domain = crate::spaces::domain(v, space)?;
    if state == "proposé" {
        v.db.execute("DELETE FROM graph_links WHERE domain=?1 AND source=?2 AND target=?3 AND kind=?4", [domain.as_str(), source, target, kind])?;
    } else {
        v.db.execute("INSERT OR REPLACE INTO graph_links VALUES(?1,?2,?3,?4,?5)", [domain.as_str(), source, target, kind, state])?;
    }
    Ok(Value::Null)
}

/// Résout un nom vers un nœud existant du graphe ou crée son identifiant + l'enregistre dans `graph_nodes`.
fn resolve_or_register_node(
    db: &rusqlite::Connection,
    domain: &str,
    graph: &Graph,
    name: &str,
    fallback_kind: &str,
) -> Result<String> {
    let name = name.trim();
    let norm = normalize(name);
    if let Some((canonical, label)) = graph.aliases.get(&norm) {
        let id = format!("{label}:{}", normalize(canonical));
        if graph.nodes.contains_key(&id) {
            return Ok(id);
        }
    }
    if let Some(node) = graph.nodes.values().find(|n| n.kind != "DOC" && n.kind != "SPEAKER" && normalize(&n.label) == norm) {
        return Ok(node.id.clone());
    }
    let id = format!("{fallback_kind}:{norm}");
    db.execute(
        "INSERT OR IGNORE INTO graph_nodes VALUES(?1,?2,?3,?4)",
        params![domain, id, name, fallback_kind],
    )?;
    db.execute("DELETE FROM graph_hidden_nodes WHERE domain=?1 AND id=?2", params![domain, id])?;
    Ok(id)
}

/// Ajoute une relation nommée depuis un vocal, une note ou une fiche en résolvant les nœuds existants,
/// ou en enregistrant proprement les nouveaux nœuds (« Moi », équipe, membre…) dans le graphe.
pub fn add_named_link(v: &mut Vault, space: Option<&str>, a: &Value) -> Result<Value> {
    ensure_extra_tables(&v.db)?;
    let source_name = crate::arg(a, "source")?.trim();
    let target_name = crate::arg(a, "target")?.trim();
    let relation = crate::arg(a, "kind")?.trim();
    let source_kind = a["sourceKind"].as_str().unwrap_or("PER");
    let target_kind = a["targetKind"].as_str().unwrap_or("PER");
    let doc_id = a["docId"].as_str();
    let valid_kind = |k: &str| ["PER", "ORG", "LOC", "PROJECT", "TERM", "NAME", "ROLE", "EVENT", "METHOD"].contains(&k);
    if source_name.is_empty()
        || target_name.is_empty()
        || normalize(source_name) == normalize(target_name)
        || relation.is_empty()
        || relation.chars().count() > 60
        || !valid_kind(source_kind)
        || !valid_kind(target_kind)
    {
        return Err("Lien invalide.".into());
    }
    // Classe les noms dans le document source s'ils y figurent.
    if let Some(id) = doc_id {
        let tx = v.db.transaction()?;
        for (name, kind) in [(source_name, source_kind), (target_name, target_kind)] {
            let exists_in_graph = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM annotations WHERE item=?1 AND norm=?2)",
                params![id, normalize(name)],
                |r| r.get::<_, bool>(0),
            )?;
            if !exists_in_graph {
                let _ = crate::voice::classify(&tx, id, Some((name, kind)));
            }
        }
        tx.commit()?;
    }
    let domain = crate::spaces::domain(v, space)?;
    let graph = build(v, space)?;
    let source_id = resolve_or_register_node(&v.db, &domain, &graph, source_name, source_kind)?;
    let target_id = resolve_or_register_node(&v.db, &domain, &graph, target_name, target_kind)?;
    if source_id == target_id {
        return Err("Lien invalide.".into());
    }
    v.db.execute(
        "INSERT OR REPLACE INTO graph_links VALUES(?1,?2,?3,?4,'ajouté')",
        [domain.as_str(), source_id.as_str(), target_id.as_str(), relation],
    )?;
    Ok(json!({"source": source_id, "target": target_id, "kind": relation}))
}

/// Ajoute plusieurs liens d'un seul coup autour d'un nœud (membres d'une équipe, pilotes, projets, sous-groupes…).
pub fn bulk_link(v: &mut Vault, space: Option<&str>, a: &Value) -> Result<Value> {
    ensure_extra_tables(&v.db)?;
    let anchor_id = crate::arg(a, "anchorId")?.trim();
    let relation = crate::arg(a, "kind")?.trim();
    let reverse = a["reverse"] == true;
    let default_kind = a["defaultKind"].as_str().unwrap_or("PER");
    let items = a["items"].as_array().ok_or("Liste vide.")?;
    if anchor_id.is_empty() || relation.is_empty() || relation.chars().count() > 60 {
        return Err("Lien invalide.".into());
    }
    let domain = crate::spaces::domain(v, space)?;
    let graph = build(v, space)?;
    let mut added = 0usize;
    for item in items {
        let node_id = if let Some(existing_id) = item["id"].as_str().filter(|s| !s.is_empty()) {
            existing_id.to_owned()
        } else {
            let name = item["name"].as_str().unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let kind = item["kind"].as_str().unwrap_or(default_kind);
            resolve_or_register_node(&v.db, &domain, &graph, name, kind)?
        };
        if node_id == anchor_id {
            continue;
        }
        let (source, target) = if reverse { (node_id.as_str(), anchor_id) } else { (anchor_id, node_id.as_str()) };
        v.db.execute(
            "INSERT OR REPLACE INTO graph_links VALUES(?1,?2,?3,?4,'ajouté')",
            [domain.as_str(), source, target, relation],
        )?;
        added += 1;
    }
    Ok(json!({"added": added}))
}

/// Fiche rapide « Nouvelle équipe / projet » : crée une note structurée et tous les liens du graphe en une action.
pub fn create_team(v: &mut Vault, space: Option<&str>, a: &Value) -> Result<Value> {
    ensure_extra_tables(&v.db)?;
    let name = crate::arg(a, "name")?.trim();
    let kind = a["kind"].as_str().unwrap_or("ORG");
    if name.is_empty() || name.chars().count() > 160 || !["ORG", "PROJECT"].contains(&kind) {
        return Err("Nom d’équipe ou de projet invalide.".into());
    }
    let parent = a["parent"].as_str().unwrap_or("").trim();
    let location = a["location"].as_str().unwrap_or("").trim();
    let manager = a["manager"].as_str().unwrap_or("").trim();
    let split_list = |key: &str| -> Vec<String> {
        a[key]
            .as_array()
            .map(|arr| arr.iter().filter_map(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default()
    };
    let leads = split_list("leads");
    let mut members = split_list("members");
    if a["includeMe"] == true && !members.iter().any(|m| normalize(m) == "moi") {
        members.push("Moi".into());
    }
    let projects = split_list("projects");

    // Construit une note lisible et propre dans l'espace courant.
    let mut lines = vec![format!("# {name}")];
    if !parent.is_empty() {
        lines.push(format!("- Fait partie de : {parent}"));
    }
    if !location.is_empty() {
        lines.push(format!("- Lieu : {location}"));
    }
    if !leads.is_empty() {
        lines.push(format!("- Pilotes / responsables : {}", leads.join(", ")));
    }
    if !manager.is_empty() {
        lines.push(format!("- Rattaché à : {manager}"));
    }
    if !members.is_empty() {
        lines.push(format!("- Membres : {}", members.join(", ")));
    }
    if !projects.is_empty() {
        lines.push(format!("- Projets : {}", projects.join(", ")));
    }
    let note_body = lines.join("\n");
    let doc_id = v.note_in(&note_body, space)?;
    v.db.execute("UPDATE items SET title=?1 WHERE id=?2", params![name, doc_id])?;

    let domain = crate::spaces::domain(v, space)?;
    let graph = build(v, space)?;
    let group_id = resolve_or_register_node(&v.db, &domain, &graph, name, kind)?;
    let mut links = 0usize;
    let mut link = |src: &str, dst: &str, rel: &str| -> Result<()> {
        if src != dst {
            v.db.execute("INSERT OR REPLACE INTO graph_links VALUES(?1,?2,?3,?4,'ajouté')", [domain.as_str(), src, dst, rel])?;
            links += 1;
        }
        Ok(())
    };
    if !parent.is_empty() {
        let p_id = resolve_or_register_node(&v.db, &domain, &graph, parent, "ORG")?;
        link(&group_id, &p_id, "part_of")?;
    }
    if !location.is_empty() {
        let l_id = resolve_or_register_node(&v.db, &domain, &graph, location, "LOC")?;
        link(&group_id, &l_id, "based")?;
    }
    if !manager.is_empty() {
        let m_id = resolve_or_register_node(&v.db, &domain, &graph, manager, "PER")?;
        link(&group_id, &m_id, "reporte à")?;
    }
    for lead in &leads {
        let id = resolve_or_register_node(&v.db, &domain, &graph, lead, "PER")?;
        link(&id, &group_id, "pilote")?;
    }
    for member in &members {
        let id = resolve_or_register_node(&v.db, &domain, &graph, member, "PER")?;
        link(&id, &group_id, "member_of")?;
    }
    for proj in &projects {
        let id = resolve_or_register_node(&v.db, &domain, &graph, proj, "PROJECT")?;
        link(&id, &group_id, "part_of")?;
    }
    Ok(json!({"docId": doc_id, "nodeId": group_id, "links": links}))
}

pub fn voice_entities(v: &Vault, item: &str) -> Result<Value> {
    let space: Option<String> = v.db.query_row("SELECT space_id FROM items WHERE id=?1", [item], |r| r.get(0))?;
    let aliases = crate::people::aliases(v, &crate::spaces::domain(v, space.as_deref())?)?;
    let mut graph = Graph { aliases, ..Graph::default() };
    collect_facts(v, &mut graph, item)?;
    unify(v, &crate::spaces::domain(v, space.as_deref())?, &mut graph)?;
    Ok(Value::Array(
        graph
            .nodes
            .into_values()
            .filter(|n| n.kind != "SPEAKER")
            .map(|n| json!({"norm":normalize(&n.label),"name":n.label,"label":n.kind}))
            .collect(),
    ))
}

fn collect_facts(v: &Vault, graph: &mut Graph, item: &str) -> Result<()> {
    let mut manual: HashMap<String, String> = HashMap::new();
    let mut q = v.db.prepare_cached("SELECT norm,label FROM annotations WHERE item=?1")?;
    for entry in q.query_map([item], |r| Ok((r.get(0)?, r.get(1)?)))? {
        let (norm, label) = entry?;
        manual.insert(norm, label);
    }
    let mut cq = v.db.prepare_cached("SELECT item,id,text,page,start FROM chunks WHERE item=?1 ORDER BY id DESC")?;
    let chunks: Vec<Chunk> = cq
        .query_map([item], |r| {
            Ok(Chunk {
                item: r.get(0)?,
                cid: r.get(1)?,
                text: r.get(2)?,
                page: r.get(3)?,
                start: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let text_by_cid: HashMap<i64, &str> = chunks.iter().map(|c| (c.cid, c.text.as_str())).collect();
    let mut mentions: HashMap<i64, Vec<(String, String)>> = HashMap::new();
    let mut mq = v.db.prepare_cached("SELECT m.chunk,m.name,m.label FROM chunks c JOIN mentions m ON m.chunk=c.id WHERE c.item=?1 ORDER BY m.chunk,m.name,m.label")?;
    for row in mq.query_map([item], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)))? {
        let (cid, name, kind): (i64, String, String) = row?;
        // Un nom marqué « Pas une entité » disparaît du graphe.
        if manual.get(&normalize(&name)).is_some_and(|l| l == "NONE") {
            continue;
        }
        // Un nom classé à la main reste tel qu'il a été sélectionné ; les autres sont nettoyés, ou écartés.
        let is_manual = manual.contains_key(&normalize(&name));
        let name = if is_manual { Some(name) } else { crate::entities::clean(&name, &kind) };
        let Some(name) = name else { continue };
        // Écarte les sous-mots coupés par le modèle NER (« At » dans « Atos »).
        if !is_manual && !text_by_cid.get(&cid).is_some_and(|t| appears_as_whole_word(t, &name)) {
            continue;
        }
        let list = mentions.entry(cid).or_default();
        if !list.iter().any(|(n, k)| *k == kind && normalize(n) == normalize(&name)) {
            list.push((name, kind));
        }
    }
    for c in chunks {
        facts(graph, &c, mentions.get(&c.cid).map(Vec::as_slice).unwrap_or_default(), Some(&manual));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_dates_and_amounts_enter_the_graph() {
        let text = "Marine Aubry, qui est Service Line Manager, signe le 5 décembre un budget de 900 euros.";
        let chunk = Chunk { item: "a".into(), cid: 1, text: text.into(), page: 0, start: 0.0 };
        let mut graph = Graph::default();
        // Le modèle d'entités prend le titre pour une organisation.
        facts(&mut graph, &chunk, &[("Marine Aubry".into(), "PER".into()), ("Service Line Manager".into(), "ORG".into())], None);
        let kinds: Vec<&str> = graph.nodes.values().map(|n| n.kind.as_str()).collect();
        for kind in ["PER", "ROLE", "DATE", "MONEY"] {
            assert!(kinds.contains(&kind), "{kind} {kinds:?}");
        }
        assert!(!kinds.contains(&"ORG"), "{kinds:?}");
        let holds = &graph.edges[&("PER:marine aubry".into(), "ROLE:service line manager".into(), "holds".into())];
        assert_eq!(holds.status, "proposé");
        assert!(graph.edges.contains_key(&("PER:marine aubry".into(), "DATE:5 decembre".into(), "together".into())));
        // Un type choisi à la main reste prioritaire.
        let mut graph = Graph::default();
        let manual = HashMap::from([(normalize("Service Line Manager"), "TERM".to_string())]);
        facts(&mut graph, &chunk, &[("Marine Aubry".into(), "PER".into())], Some(&manual));
        assert!(!graph.nodes.values().any(|n| n.kind == "ROLE"));
        assert!(!graph.edges.keys().any(|k| k.2 == "holds"));
    }
    #[test]
    fn words_classified_by_hand_link_like_detected_ones() {
        let text = "Marine Aubry, qui est SLM, prépare le salon Horizon avec la méthode Kanban.";
        let chunk = Chunk { item: "a".into(), cid: 1, text: text.into(), page: 0, start: 0.0 };
        let manual: HashMap<String, String> = [("slm", "ROLE"), ("salon horizon", "EVENT"), ("kanban", "METHOD")]
            .map(|(a, b)| (a.to_string(), b.to_string())).into();
        // Les classements manuels arrivent aussi comme mentions, avec le nom tel que sélectionné.
        let mentions = [("Marine Aubry", "PER"), ("SLM", "ROLE"), ("salon Horizon", "EVENT"), ("Kanban", "METHOD")]
            .map(|(a, b)| (a.to_string(), b.to_string()));
        let mut graph = Graph::default();
        facts(&mut graph, &chunk, &mentions, Some(&manual));
        let has = |a: &str, b: &str, k: &str| graph.edges.contains_key(&(a.into(), b.into(), k.into()));
        assert!(has("PER:marine aubry", "ROLE:slm", "holds"), "{:?}", graph.edges.keys().collect::<Vec<_>>());
        assert!(has("PER:marine aubry", "EVENT:salon horizon", "together"));
        assert!(has("PER:marine aubry", "METHOD:kanban", "together"));
        assert_eq!(graph.nodes.values().filter(|n| n.kind == "EVENT").count(), 1);
    }
    #[test]
    fn common_phrasings_become_relations() {
        let text = "Inès Morel travaille chez Banque Sorel à Paris. Hugo Lenoir a rejoint Rivage comme développeur. Clara Vidal travaille avec Lise Dorval. Paul Ricard habite à Nantes.";
        let chunk = Chunk { item: "a".into(), cid: 1, text: text.into(), page: 0, start: 0.0 };
        let mut graph = Graph::default();
        let names = [("Inès Morel", "PER"), ("Banque Sorel", "ORG"), ("Hugo Lenoir", "PER"), ("Rivage", "ORG"), ("Clara Vidal", "PER"), ("Lise Dorval", "PER"), ("Paul Ricard", "PER"), ("Nantes", "LOC")]
            .map(|(a, b)| (a.to_string(), b.to_string()));
        facts(&mut graph, &chunk, &names, None);
        let has = |a: &str, b: &str, k: &str| graph.edges.contains_key(&(a.into(), b.into(), k.into()));
        assert!(has("PER:ines morel", "ORG:banque sorel", "works"), "{:?}", graph.edges.keys().collect::<Vec<_>>());
        assert!(has("PER:hugo lenoir", "ORG:rivage", "works"));
        assert!(has("PER:clara vidal", "PER:lise dorval", "collaborates"));
        assert!(has("PER:paul ricard", "LOC:nantes", "based"));
    }
    #[test]
    fn a_pronoun_is_not_a_name() {
        let text = "Lise Dorval est la cheffe de projet de Nacrel. Elle collabore avec Timéo Brac. Il travaille chez Rivage.";
        let chunk = Chunk { item: "a".into(), cid: 1, text: text.into(), page: 0, start: 0.0 };
        let mut graph = Graph::default();
        facts(&mut graph, &chunk, &[("Lise Dorval".into(), "PER".into()), ("Timéo Brac".into(), "PER".into())], None);
        let labels: Vec<&str> = graph.nodes.values().map(|n| n.label.as_str()).collect();
        assert!(!labels.contains(&"Elle") && !labels.contains(&"Il"), "{labels:?}");
        assert!(!graph.edges.keys().any(|k| k.2 == "collaborates" || k.2 == "works"));
    }
    #[test]
    fn a_reviewed_link_follows_a_rename() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut vault, _) = Vault::create(dir.path(), "0042")?;
        let id = vault.note("Karim Ostel travaille chez Rivage.")?;
        crate::voice::annotate(&mut vault, &id, "Karim Ostel", "PER")?;
        let works = |v: &Vault| -> Result<Vec<(String, String)>> {
            Ok(snapshot(v)?["edges"].as_array().unwrap().iter().filter(|e| e["kind"] == "works")
                .map(|e| (e["source"].as_str().unwrap().to_owned(), e["status"].as_str().unwrap().to_owned())).collect())
        };
        let (source, target) = {
            let data = snapshot(&vault)?;
            let edge = data["edges"].as_array().unwrap().iter().find(|e| e["kind"] == "works").unwrap().clone();
            (edge["source"].as_str().unwrap().to_owned(), edge["target"].as_str().unwrap().to_owned())
        };
        review_link(&vault, None, &json!({"source":source,"target":target,"kind":"works","state":"confirmé"}))?;
        crate::people::rename(&mut vault, None, "Karim Ostel", "Karim Hostel", "PER", true)?;
        assert_eq!(works(&vault)?, [("PER:karim hostel".to_owned(), "confirmé".to_owned())]);
        Ok(())
    }
    #[test]
    fn one_spelling_is_one_node_unless_typed_twice_by_hand() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut vault, _) = Vault::create(dir.path(), "0042")?;
        let first = vault.note("Leclerc vient lundi.")?;
        let second = vault.note("Le magasin Leclerc ouvre.")?;
        for (item, label) in [(&first, "PER"), (&second, "ORG")] {
            vault.db.execute("INSERT INTO mentions SELECT id,?2,'Leclerc','leclerc' FROM chunks WHERE item=?1", [item.as_str(), label])?;
        }
        let found = |v: &Vault| -> Result<Vec<String>> {
            Ok(snapshot(v)?["nodes"].as_array().unwrap().iter().filter(|n| n["label"] == "Leclerc").map(|n| n["id"].as_str().unwrap().to_owned()).collect())
        };
        assert_eq!(found(&vault)?, ["PER:leclerc"]);
        let mentions = snapshot(&vault)?["edges"].as_array().unwrap().iter().filter(|e| e["kind"] == "mentions" && e["target"] == "PER:leclerc").count();
        assert_eq!(mentions, 2);
        // Un type choisi à la main l'emporte sur les détections.
        crate::voice::annotate(&mut vault, &second, "Leclerc", "ORG")?;
        assert_eq!(found(&vault)?, ["ORG:leclerc"]);
        crate::voice::annotate(&mut vault, &first, "Leclerc", "PER")?;
        assert_eq!(found(&vault)?.len(), 2);
        assert!(crate::people::overview(&vault, None)?["pairs"].as_array().unwrap().is_empty());
        Ok(())
    }
    #[test]
    fn evidence_is_local_and_purged() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut vault, _) = Vault::create(dir.path(), "0042")?;
        let id =
            vault.note("Le projet Atlas utilise MapLibre. Alice ne travaille pas chez Contoso. Alice travaille chez Rivage ? Nous utilisons PostgreSQL et MapLibre pour la carte.")?;
        let data = snapshot(&vault)?;
        let edges = data["edges"].as_array().unwrap();
        let uses = edges.iter().find(|e| e["kind"] == "uses").unwrap();
        assert_eq!(uses["source"], "PROJECT:atlas");
        assert_eq!(uses["target"], "TERM:maplibre");
        assert_eq!(uses["proofs"][0]["item"], id);
        assert!(!edges.iter().any(|e| e["kind"] == "works"));
        assert!(edges.iter().any(|e| e["kind"] == "uses"
            && e["source"].as_str().unwrap().starts_with("speaker:")
            && e["target"] == "TERM:postgresql"));
        vault.remove(&id)?;
        assert!(snapshot(&vault)?["nodes"].as_array().unwrap().is_empty());
        Ok(())
    }
    #[test]
    fn ignore_entity_removes_word_from_mentions_and_graph() -> Result<()> {
        assert_eq!(crate::entities::clean("Pareil", "PER"), None);
        let dir = tempfile::tempdir()?;
        let (mut vault, _) = Vault::create(dir.path(), "0042")?;
        let id = vault.note("Zorglub travaille chez Rivage.")?;
        crate::voice::annotate(&mut vault, &id, "Zorglub", "PER")?;
        assert!(snapshot(&vault)?["nodes"].as_array().unwrap().iter().any(|n| n["label"] == "Zorglub"));
        crate::voice::annotate(&mut vault, &id, "Zorglub", "NONE")?;
        assert!(!snapshot(&vault)?["nodes"].as_array().unwrap().iter().any(|n| n["label"] == "Zorglub"));
        Ok(())
    }
    #[test]
    fn separate_sentences_do_not_create_together_edges_and_hierarchy_is_extracted() {
        let text = "Samir Kazani gère Flavien Louillon. Nadia Benali bosse chez Rados.";
        let chunk = Chunk { item: "a".into(), cid: 1, text: text.into(), page: 0, start: 0.0 };
        let names = [("Samir Kazani", "PER"), ("Flavien Louillon", "PER"), ("Nadia Benali", "PER"), ("Rados", "ORG")]
            .map(|(a, b)| (a.to_string(), b.to_string()));
        let mut graph = Graph::default();
        facts(&mut graph, &chunk, &names, None);
        assert!(graph.edges.contains_key(&("PER:samir kazani".into(), "PER:flavien louillon".into(), "responsable".into())));
        assert!(graph.edges.contains_key(&("PER:nadia benali".into(), "ORG:rados".into(), "works".into())));
        // Deux personnes citées dans deux phrases différentes ne sont pas reliées par « together ».
        assert!(!graph.edges.keys().any(|(a, b, k)| k == "together"
            && ((a == "PER:samir kazani" && b == "PER:nadia benali") || (a == "PER:nadia benali" && b == "PER:samir kazani"))));
    }
    #[test]
    fn subword_fragment_is_rejected_and_team_bulk_creation_works() -> Result<()> {
        // « At » découpé dans « Atos » est écarté, alors qu'un sigle tout en majuscules (« IA », « UK ») passe.
        assert_eq!(crate::entities::clean("At", "LOC"), None);
        assert_eq!(crate::entities::clean("UK", "LOC"), Some("UK".into()));
        assert!(!appears_as_whole_word("Dans Atos France", "At"));
        assert!(appears_as_whole_word("Dans Atos France", "Atos"));

        let dir = tempfile::tempdir()?;
        let (mut vault, _) = Vault::create(dir.path(), "0042")?;
        let created = create_team(
            &mut vault,
            None,
            &json!({
                "name": "Centre de compétences SIG",
                "kind": "ORG",
                "parent": "Atos",
                "location": "Toulouse",
                "manager": "Éric Rousseau",
                "leads": ["Marina Potdevin", "Véronique Lévy"],
                "members": ["Clarice Fotso", "Julien Faure"],
                "includeMe": true,
                "projects": []
            }),
        )?;
        assert_eq!(created["nodeId"], "ORG:centre de competences sig");
        let snap = snapshot(&vault)?;
        let edges = snap["edges"].as_array().unwrap();
        let has = |s: &str, k: &str, t: &str| edges.iter().any(|e| e["source"] == s && e["kind"] == k && e["target"] == t);
        assert!(has("ORG:centre de competences sig", "part_of", "ORG:atos"));
        assert!(has("ORG:centre de competences sig", "based", "LOC:toulouse"));
        assert!(has("PER:marina potdevin", "pilote", "ORG:centre de competences sig"));
        assert!(has("PER:clarice fotso", "member_of", "ORG:centre de competences sig"));
        assert!(has("PER:moi", "member_of", "ORG:centre de competences sig"));

        // Masquer un nœud le retire proprement du graphe.
        hide_node(&mut vault, None, "PER:julien faure")?;
        let after = snapshot(&vault)?;
        assert!(!after["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "PER:julien faure"));
        Ok(())
    }
}
