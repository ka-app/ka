//! Les entités du graphe vues une par une : noms nettoyés, importance, page d'entité (résumé sourcé,
//! chronologie, documents liés) et rapprochements suggérés. Rien n'est écrit sans un oui de l'utilisateur.

use crate::graph::{Graph, Node};
use crate::vault::{normalize, Result, Vault};
use petgraph::graph::{NodeIndex, UnGraph};
use regex::Regex;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

/// Les types qui ont une page et peuvent être rapprochés.
pub const ENTITY_KINDS: [&str; 10] = ["PER", "NAME", "ORG", "PROJECT", "LOC", "TERM", "ROLE", "EVENT", "METHOD", "SPEAKER"];
/// Les types que le modèle de reconnaissance propose seul : ce sont eux qu'on nettoie.
const DETECTED: [&str; 3] = ["PER", "ORG", "LOC"];

static CIVILITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?i:m\.|mr\.?|mme\.?|mlle\.?|monsieur|madame|mademoiselle|dr\.?|docteure?|pr\.?|professeure?|me|ma[iî]tre)\s+").unwrap()
});
// Seuls les petits mots en minuscule sont retirés : « La Poste », « Le Mans » ou « L’Oréal » restent entiers.
static FUNCTION_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:le|la|les|l['’]|du|des|de la|de l['’]|de|d['’]|au|aux|chez|à|a|et|avec|par|pour)\s*").unwrap()
});

/// Le nom tel qu'il doit entrer dans le graphe, ou None pour un faux positif du modèle d'entités.
pub fn clean(name: &str, kind: &str) -> Option<String> {
    let mut text = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if !DETECTED.contains(&kind) {
        return (!text.is_empty()).then_some(text);
    }
    if text.contains('#') {
        return None;
    }
    let edge = |c: char| c.is_whitespace() || "«»\"“”‘’'()[]{}<>,;:!?…–—-*_/\\|".contains(c);
    loop {
        let before = text.len();
        text = text.trim_matches(edge).to_owned();
        // Un point final tombe, sauf après une initiale (« J. ») ou une abréviation (« Inc. »).
        if let Some(stripped) = text.strip_suffix('.') {
            let last = stripped.rsplit(' ').next().unwrap_or("");
            if last.chars().count() > 1 && !["inc", "ltd", "co", "corp", "st", "ste"].contains(&normalize(last).as_str()) {
                text = stripped.to_owned();
            }
        }
        if let Some(m) = FUNCTION_WORDS.find(&text) {
            if m.end() < text.len() && text[m.end()..].chars().next().is_some_and(char::is_uppercase) {
                text = text[m.end()..].to_owned();
            }
        }
        if kind == "PER" {
            if let Some(m) = CIVILITY.find(&text) {
                if text[m.end()..].chars().next().is_some_and(char::is_uppercase) {
                    text = text[m.end()..].to_owned();
                }
            }
        }
        if text.len() == before {
            break;
        }
    }
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let words: Vec<&str> = text.split(' ').collect();
    if letters < 2 || text.chars().count() > 80 || words.len() > 6 {
        return None;
    }
    // Un fragment de 2 lettres avec minuscule (« At » découpé dans « Atos ») est un faux positif ;
    // seuls les sigles tout en majuscules (« UK », « IA », « RH ») passent à 2 lettres.
    if letters == 2 && !text.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase) {
        return None;
    }
    // Un nom propre porte au moins une majuscule.
    if !text.chars().any(char::is_uppercase) {
        return None;
    }
    // « Merci », « Lundi », « Bonjour » en tête de phrase ne sont pas des noms.
    if words.len() == 1 && crate::names::COMMON.contains(&format!(" {} ", normalize(&text))) {
        return None;
    }
    Some(text)
}

/// L'importance de chaque nœud : un PageRank sur le graphe non orienté, ramené entre 0 et 1.
pub(crate) fn rank(graph: &mut Graph) {
    let (net, index) = network(graph, |_| true);
    let n = net.node_count();
    if n == 0 {
        return;
    }
    let damping = 0.85;
    let mut score = vec![1.0 / n as f64; n];
    for _ in 0..30 {
        let mut next = vec![(1.0 - damping) / n as f64; n];
        let mut lost = 0.0;
        for a in net.node_indices() {
            let degree = net.neighbors(a).count();
            if degree == 0 {
                lost += score[a.index()];
                continue;
            }
            let share = damping * score[a.index()] / degree as f64;
            for b in net.neighbors(a) {
                next[b.index()] += share;
            }
        }
        for s in &mut next {
            *s += damping * lost / n as f64;
        }
        score = next;
    }
    let top = score.iter().cloned().fold(f64::MIN, f64::max).max(f64::MIN_POSITIVE);
    for (id, at) in index {
        if let Some(node) = graph.nodes.get_mut(&id) {
            node.rank = (score[at.index()] / top * 1000.0).round() / 1000.0;
        }
    }
}

/// Le graphe vu par petgraph : un sommet par nœud, une arête par paire reliée (quel que soit le type de lien).
fn network(graph: &Graph, keep: impl Fn(&str) -> bool) -> (UnGraph<String, ()>, HashMap<String, NodeIndex>) {
    let mut net = UnGraph::new_undirected();
    let mut index = HashMap::new();
    for id in graph.nodes.keys().filter(|id| keep(id)) {
        index.insert(id.clone(), net.add_node(id.clone()));
    }
    let mut seen = HashSet::new();
    for e in graph.edges.values() {
        let (Some(&a), Some(&b)) = (index.get(&e.source), index.get(&e.target)) else { continue };
        let pair = if a < b { (a, b) } else { (b, a) };
        if a != b && seen.insert(pair) {
            net.add_edge(a, b, ());
        }
    }
    (net, index)
}

/// Le plus court chemin entre deux entités par des relations (les dépôts ne servent pas de pont).
pub fn path(v: &Vault, space: Option<&str>, from: &str, to: &str) -> Result<Value> {
    let graph = crate::graph::build(v, space)?;
    let (net, index) = network(&graph, |id| !id.starts_with("doc:"));
    let (Some(&a), Some(&b)) = (index.get(from), index.get(to)) else {
        return Err("Entité introuvable.".into());
    };
    let Some((_, hops)) = petgraph::algo::astar(&net, a, |n| n == b, |_| 1, |_| 0) else {
        return Ok(json!({"found": false, "steps": []}));
    };
    let mut steps = Vec::new();
    for pair in hops.windows(2) {
        let (x, y) = (&net[pair[0]], &net[pair[1]]);
        // Le lien le plus parlant entre deux voisins : une relation écrite plutôt qu'un « cités ensemble ».
        let edge = graph
            .edges
            .values()
            .filter(|e| (e.source == *x && e.target == *y) || (e.source == *y && e.target == *x))
            .min_by_key(|e| (e.kind == "together", std::cmp::Reverse(e.count)));
        if let Some(e) = edge {
            steps.push(json!({"source": e.source, "target": e.target, "kind": e.kind, "status": e.status, "proof": e.proofs.first()}));
        }
    }
    let nodes: Vec<&Node> = hops.iter().filter_map(|i| graph.nodes.get(&net[*i])).collect();
    Ok(json!({"found": true, "nodes": nodes, "steps": steps}))
}

// ---------- Page d'entité ----------

/// Le texte normalisé entouré d'espaces, sans ponctuation : une recherche de mot entier devient un `contains`.
fn padded(text: &str) -> String {
    let flat: String = normalize(text).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    format!(" {} ", flat.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn says(sentence: &str, names: &[String]) -> bool {
    let said = padded(sentence);
    names.iter().any(|n| n.trim().len() > 1 && said.contains(n.as_str()))
}

const MONTHS: [&str; 12] = ["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"];

/// Jour civil d'un horodatage Unix (UTC), sans dépendance.
pub(crate) fn ymd(secs: i64) -> (i32, u32, u32) {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400) as i32 + i32::from(m <= 2);
    (y, m, d)
}

/// Une date écrite (« 5 décembre 2025 », « cinq mars », « 05/12/2025 », « 2025-12-05 ») en (année, mois, jour).
/// Sans année, celle du dépôt est prise.
pub(crate) fn parse_date(label: &str, year: i32) -> Option<(i32, u32, u32)> {
    let text = crate::basics::key("DATE", label);
    let valid = |y: i32, m: u32, d: u32| ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d));
    if let Some((y, rest)) = text.split_once('-') {
        let mut parts = rest.split('-');
        let (m, d) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        return valid(y.parse().ok()?, m, d);
    }
    if text.contains('/') {
        let parts: Vec<&str> = text.split('/').collect();
        let (d, m) = (parts.first()?.parse().ok()?, parts.get(1)?.parse().ok()?);
        let y = match parts.get(2).and_then(|y| y.parse::<i32>().ok()) {
            Some(y) if y < 100 => 2000 + y,
            Some(y) => y,
            None => year,
        };
        return valid(y, m, d);
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let d: u32 = words.first()?.parse().ok()?;
    let m = MONTHS.iter().position(|m| words.get(1) == Some(m))? as u32 + 1;
    let y = words.get(2).and_then(|y| y.parse().ok()).unwrap_or(year);
    valid(y, m, d)
}

struct Sentence {
    text: String,
    item: String,
    cid: i64,
    page: u32,
    start: f64,
}

/// Plus une phrase relie l'entité à d'autres noms, à une date ou à une action, plus elle résume.
fn weight(text: &str, others: &[String]) -> i32 {
    static ACTION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:est|sont|était|sera|travaille|dirige|gère|utilise|participe|prépare|organise|signe|valide|décide|livre|lance|rejoint|crée|fonde|habite|vit|représente|pilote|anime|responsable|chef|cheffe|client|fournisseur|partenaire)\b").unwrap()
    });
    let len = text.chars().count() as i32;
    let mut score = 0;
    let said = padded(text);
    score += 2 * others.iter().filter(|o| said.contains(o.as_str())).count().min(3) as i32;
    if ACTION.is_match(text) {
        score += 2;
    }
    if !crate::basics::spans(text).is_empty() {
        score += 1;
    }
    if !(30..=280).contains(&len) {
        score -= 2;
    }
    score
}

/// Le nœud demandé, même sous un ancien nom ou un autre type détecté : un nom cliqué dans un texte
/// arrive avec son type et sa forme lue, pas toujours avec l'identifiant gardé par le graphe.
pub(crate) fn resolve(graph: &Graph, id: &str) -> Option<String> {
    if graph.nodes.contains_key(id) {
        return Some(id.to_owned());
    }
    let (kind, name) = id.split_once(':')?;
    let name = normalize(name);
    if let Some((canonical, label)) = graph.aliases.get(&name) {
        let merged = format!("{label}:{}", normalize(canonical));
        if graph.nodes.contains_key(&merged) {
            return Some(merged);
        }
    }
    // Même écriture, autre type : la case gardée après réunion.
    graph
        .nodes
        .values()
        .filter(|n| n.kind != "DOC" && normalize(&n.label) == name)
        .max_by_key(|n| (n.kind == kind, (n.rank * 1000.0) as i64))
        .map(|n| n.id.clone())
}

/// Tout ce que le coffre sait d'une entité, chaque phrase avec sa source.
pub fn page(v: &Vault, space: Option<&str>, id: &str) -> Result<Value> {
    let mut graph = crate::graph::build(v, space)?;
    rank(&mut graph);
    let id = resolve(&graph, id).ok_or("Cette entité n'existe plus dans cet espace.")?;
    let id = id.as_str();
    let node = graph.nodes[id].clone();
    let domain = crate::spaces::domain(v, space)?;
    // Les noms sous lesquels elle apparaît : le sien, et ceux qui lui ont été réunis.
    let mut aliases: Vec<String> = Vec::new();
    let mut q = v.db.prepare("SELECT spelled,canonical FROM person_aliases WHERE domain=?1 ORDER BY spelled")?;
    for row in q.query_map([&domain], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (spelled, canonical) = row?;
        if normalize(&canonical) == normalize(&node.label) && normalize(&spelled) != normalize(&node.label) {
            aliases.push(spelled);
        }
    }
    let names: Vec<String> = std::iter::once(&node.label).chain(&aliases).map(|n| padded(n)).collect();
    let docs: Vec<&crate::graph::Edge> = graph.edges.values().filter(|e| e.kind == "mentions" && e.target == id).collect();
    let others: Vec<String> = graph
        .edges
        .values()
        .filter(|e| e.kind != "mentions" && (e.source == id || e.target == id))
        .filter_map(|e| graph.nodes.get(if e.source == id { &e.target } else { &e.source }))
        .filter(|n| n.kind != "DATE" && n.kind != "MONEY" && n.kind != "CONTACT")
        .map(|n| padded(&n.label))
        .collect();

    let mut documents = Vec::new();
    let mut sentences: Vec<(i32, usize, Sentence)> = Vec::new();
    let mut timeline = Vec::new();
    let mut info = v.db.prepare_cached("SELECT title,kind,created FROM items WHERE id=?1")?;
    let mut chunks = v.db.prepare_cached("SELECT id,text,page,start FROM chunks WHERE item=?1 ORDER BY ord")?;
    for (rank_doc, edge) in docs.iter().enumerate().take(80) {
        let item = edge.source.trim_start_matches("doc:").to_owned();
        let Ok((title, kind, created)) = info.query_row([&item], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))) else {
            continue;
        };
        let year = ymd(created).0;
        let mut first: Option<Value> = None;
        let mut said = 0;
        let rows = chunks
            .query_map([&item], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, u32>(2)?, r.get::<_, f64>(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (cid, text, page, start) in rows {
            for range in crate::basics::sentences(&text) {
                let sentence = text[range].trim();
                if sentence.is_empty() || !says(sentence, &names) {
                    continue;
                }
                said += 1;
                let source = json!({"item": item, "cid": cid, "page": page, "start": start, "title": title, "kind": kind});
                if first.is_none() {
                    first = Some(json!({"text": sentence, "cid": cid, "page": page, "start": start}));
                }
                // Une question ne dit rien de vrai sur l'entité.
                if !sentence.ends_with('?') {
                    sentences.push((weight(sentence, &others), rank_doc, Sentence { text: sentence.to_owned(), item: item.clone(), cid, page, start }));
                }
                for span in crate::basics::spans(sentence).into_iter().filter(|s| s.kind == "DATE") {
                    if let Some((y, m, d)) = parse_date(&span.label, year) {
                        timeline.push(json!({"date": format!("{y:04}-{m:02}-{d:02}"), "label": span.label, "text": sentence,
                            "source": source, "type": "date", "sort": y as i64 * 10_000 + m as i64 * 100 + d as i64}));
                    }
                }
            }
        }
        let (y, m, d) = ymd(created);
        timeline.push(json!({"date": format!("{y:04}-{m:02}-{d:02}"), "label": "", "text": title,
            "source": {"item": item, "cid": first.as_ref().map(|f| f["cid"].clone()), "title": title, "kind": kind},
            "type": "dépôt", "sort": y as i64 * 10_000 + m as i64 * 100 + d as i64}));
        documents.push(json!({"id": item, "title": title, "kind": kind, "created": created, "count": said.max(edge.count), "quote": first}));
    }
    documents.sort_by_key(|d| std::cmp::Reverse(d["created"].as_i64().unwrap_or(0)));
    timeline.sort_by_key(|t| (t["sort"].as_i64().unwrap_or(0), t["type"] == "dépôt"));
    // Plusieurs dépôts du même jour tiennent sur une ligne : « cité dans 4 dépôts ».
    let mut merged: Vec<Value> = Vec::new();
    for t in timeline {
        if let Some(last) = merged.last_mut().filter(|l| l["type"] == "dépôt" && t["type"] == "dépôt" && l["date"] == t["date"]) {
            let mut titles = last["titles"].as_array().cloned().unwrap_or_else(|| vec![last["text"].clone()]);
            titles.push(t["text"].clone());
            last["text"] = json!(format!("{} dépôts", titles.len()));
            last["titles"] = json!(titles);
        } else {
            merged.push(t);
        }
    }
    let mut timeline = merged;
    // Le même événement lu dans deux passages n'apparaît qu'une fois.
    let mut seen = HashSet::new();
    timeline.retain(|t| seen.insert((t["date"].to_string(), normalize(t["text"].as_str().unwrap_or("")))));

    // Résumé : les phrases les plus parlantes, une par dépôt d'abord, sans doublon.
    sentences.sort_by_key(|(score, doc, _)| (std::cmp::Reverse(*score), *doc));
    let mut summary: Vec<&Sentence> = Vec::new();
    let mut texts = HashSet::new();
    let mut used = HashSet::new();
    for pass in 0..2 {
        for (score, _, s) in &sentences {
            if summary.len() >= 5 || (*score < 0 && !summary.is_empty()) {
                break;
            }
            if (pass == 0 && used.contains(&s.item)) || !texts.insert(padded(&s.text)) {
                continue;
            }
            used.insert(s.item.clone());
            summary.push(s);
        }
    }
    let title_of = |item: &str| documents.iter().find(|d| d["id"] == item).map(|d| d["title"].clone()).unwrap_or(Value::Null);
    let summary: Vec<Value> = summary
        .into_iter()
        .map(|s| json!({"text": s.text, "item": s.item, "cid": s.cid, "page": s.page, "start": s.start, "title": title_of(&s.item)}))
        .collect();

    let mut relations: Vec<Value> = graph
        .edges
        .values()
        .filter(|e| e.kind != "mentions" && (e.source == id || e.target == id))
        .filter_map(|e| {
            let other = graph.nodes.get(if e.source == id { &e.target } else { &e.source })?;
            Some(json!({"source": e.source, "target": e.target, "kind": e.kind, "status": e.status, "count": e.count,
                "proofs": e.proofs, "other": other}))
        })
        .collect();
    // Les relations écrites d'abord, puis les plus fréquentes.
    relations.sort_by_key(|r| (r["kind"] == "together", std::cmp::Reverse(r["count"].as_u64().unwrap_or(0))));

    // Le voisinage immédiat pour la petite carte : au plus 24 voisins, les plus importants.
    let mut near: Vec<&Node> = relations.iter().filter_map(|r| graph.nodes.get(r["other"]["id"].as_str()?)).collect();
    near.sort_by(|a, b| b.rank.total_cmp(&a.rank));
    near.dedup_by_key(|n| n.id.clone());
    near.truncate(24);
    let mut ids: HashSet<&str> = near.iter().map(|n| n.id.as_str()).collect();
    ids.insert(id);
    let ego_nodes: Vec<&Node> = ids.iter().filter_map(|i| graph.nodes.get(*i)).collect();
    let ego_edges: Vec<Value> = graph
        .edges
        .values()
        .filter(|e| e.kind != "mentions" && ids.contains(e.source.as_str()) && ids.contains(e.target.as_str()))
        .map(|e| json!({"source": e.source, "target": e.target, "kind": e.kind, "status": e.status, "count": e.count, "proofs": []}))
        .collect();

    let rejected = refused(v, &domain)?;
    let suggestions = suggest(&graph, &rejected, Some(id), 8);
    // Les doublons probables de cette entité, tels que la liste « À trancher » les propose.
    let people = crate::people::overview(v, space)?;
    let duplicates: Vec<Value> = people["pairs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["keep"]["id"] == id || p["other"]["id"] == id)
        .cloned()
        .collect();
    Ok(json!({
        "node": node,
        "aliases": aliases,
        "documents": documents,
        "summary": summary,
        "timeline": timeline,
        "relations": relations,
        "neighbors": {"nodes": ego_nodes, "edges": ego_edges},
        "suggestions": suggestions,
        "duplicates": duplicates,
    }))
}

// ---------- Rapprochements suggérés ----------

/// La relation proposée par défaut entre deux types : l'utilisateur peut la changer avant d'accepter.
fn default_kind(a: &str, b: &str) -> (&'static str, bool) {
    // Le booléen dit s'il faut inverser le sens pour que la phrase se lise.
    match (a, b) {
        ("PER", "ORG") => ("works", false),
        ("ORG", "PER") => ("works", true),
        ("PER", "PROJECT") => ("contributes", false),
        ("PROJECT", "PER") => ("contributes", true),
        ("PROJECT", "TERM") | ("PROJECT", "METHOD") | ("ORG", "TERM") => ("uses", false),
        ("TERM", "PROJECT") | ("METHOD", "PROJECT") | ("TERM", "ORG") => ("uses", true),
        ("PER", "LOC") | ("ORG", "LOC") | ("PROJECT", "LOC") => ("based", false),
        ("LOC", "PER") | ("LOC", "ORG") | ("LOC", "PROJECT") => ("based", true),
        ("PER", "PER") => ("collaborates", false),
        _ => ("lié à", false),
    }
}

/// Les paires que l'utilisateur a refusé de relier, dans les deux sens.
pub(crate) fn refused(v: &Vault, domain: &str) -> Result<HashSet<(String, String)>> {
    let mut q = v.db.prepare("SELECT source,target FROM graph_links WHERE domain=?1 AND kind=?2 AND state='rejeté'")?;
    let rows = q
        .query_map(params![domain, SUGGESTED], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().flat_map(|(a, b)| [(a.clone(), b.clone()), (b, a)]).collect())
}

/// La clé sous laquelle un rapprochement refusé est retenu dans `graph_links`.
pub const SUGGESTED: &str = "lié à";

/// Des paires d'entités souvent citées dans les mêmes dépôts, ou qui partagent des voisins, sans relation écrite.
/// Score : dépôts en commun, plus l'indice d'Adamic-Adar sur les voisins communs.
pub(crate) fn suggest(graph: &Graph, rejected: &HashSet<(String, String)>, focus: Option<&str>, limit: usize) -> Vec<Value> {
    let wanted = |id: &str| graph.nodes.get(id).is_some_and(|n| ENTITY_KINDS.contains(&n.kind.as_str()) && n.kind != "SPEAKER");
    // Les dépôts de chaque entité, et les entités de chaque dépôt.
    let mut docs_of: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut in_doc: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in graph.edges.values().filter(|e| e.kind == "mentions" && wanted(&e.target)) {
        docs_of.entry(&e.target).or_default().insert(&e.source);
        in_doc.entry(&e.source).or_default().push(&e.target);
    }
    // Voisins par relation (écrite ou « cités ensemble ») ; une relation écrite ferme la paire.
    let mut neighbors: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut linked: HashSet<(&str, &str)> = HashSet::new();
    for e in graph.edges.values().filter(|e| e.kind != "mentions" && wanted(&e.source) && wanted(&e.target)) {
        neighbors.entry(&e.source).or_default().insert(&e.target);
        neighbors.entry(&e.target).or_default().insert(&e.source);
        if e.kind != "together" {
            linked.insert((&e.source, &e.target));
            linked.insert((&e.target, &e.source));
        }
    }
    let ordered = |a: &'_ str, b: &'_ str| -> (String, String) { if a < b { (a.into(), b.into()) } else { (b.into(), a.into()) } };
    let mut candidates: HashSet<(String, String)> = HashSet::new();
    let concerns = |a: &str, b: &str| focus.is_none_or(|f| a == f || b == f);
    // Un dépôt qui énumère trop de noms ne dit rien de leurs liens.
    for names in in_doc.values().filter(|n| n.len() <= 40) {
        for (i, a) in names.iter().enumerate() {
            for b in &names[i + 1..] {
                if a != b && concerns(a, b) {
                    candidates.insert(ordered(a, b));
                }
            }
        }
    }
    for list in neighbors.values().filter(|n| n.len() <= 50) {
        let list: Vec<&&str> = list.iter().collect();
        for (i, a) in list.iter().enumerate() {
            for b in &list[i + 1..] {
                if concerns(a, b) {
                    candidates.insert(ordered(a, b));
                }
            }
        }
    }
    let none = HashSet::new();
    let mut found: Vec<(f64, Value)> = Vec::new();
    for (a, b) in candidates {
        if linked.contains(&(a.as_str(), b.as_str())) || rejected.contains(&(a.clone(), b.clone())) {
            continue;
        }
        let (na, nb) = (&graph.nodes[&a], &graph.nodes[&b]);
        // Deux dates ou deux montants ne se relient pas ; un rôle se relie par « a pour rôle », déjà proposé ailleurs.
        if na.kind == "ROLE" || nb.kind == "ROLE" {
            continue;
        }
        let (da, db) = (docs_of.get(a.as_str()).unwrap_or(&none), docs_of.get(b.as_str()).unwrap_or(&none));
        let shared_docs: Vec<&str> = da.intersection(db).copied().collect();
        let (xa, xb) = (neighbors.get(a.as_str()).unwrap_or(&none), neighbors.get(b.as_str()).unwrap_or(&none));
        let common: Vec<&str> = xa.intersection(xb).copied().collect();
        let adamic: f64 = common.iter().map(|z| 1.0 / (neighbors[z].len() as f64).ln().max(0.5)).sum();
        let together = xa.contains(b.as_str());
        // Une seule co-citation ne suffit pas : il faut la répétition (et qu'elle pèse pour l'un des deux),
        // ou un entourage commun nettement partagé.
        let overlap = shared_docs.len() as f64 / da.len().min(db.len()).max(1) as f64;
        let repeated = shared_docs.len() >= 2 && overlap >= 0.34;
        let surrounded = !shared_docs.is_empty() && common.len() >= 3 && adamic >= 1.5;
        if !repeated && !surrounded {
            continue;
        }
        let score = shared_docs.len() as f64 * (0.5 + overlap) + 0.5 * adamic + if together { 0.5 } else { 0.0 };
        let mut why = Vec::new();
        if shared_docs.len() >= 2 {
            why.push(format!("cités dans les mêmes {} dépôts", shared_docs.len()));
        }
        if !common.is_empty() {
            let mut names: Vec<&str> = common.iter().filter_map(|z| graph.nodes.get(*z)).map(|n| n.label.as_str()).collect();
            names.sort();
            let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            why.push(if common.len() == 1 { format!("un voisin commun : {shown}") } else { format!("{} voisins communs : {shown}", common.len()) });
        }
        let (kind, flip) = default_kind(&na.kind, &nb.kind);
        let (source, target) = if flip { (&b, &a) } else { (&a, &b) };
        let mut docs: Vec<&str> = shared_docs.iter().map(|d| d.trim_start_matches("doc:")).collect();
        docs.sort();
        docs.truncate(5);
        found.push((
            score,
            json!({"source": source, "target": target, "kind": kind, "score": (score * 100.0).round() / 100.0,
                "reason": why.join(" · "), "documents": docs, "together": together}),
        ));
    }
    found.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1["source"].as_str().cmp(&y.1["source"].as_str())));
    // Pas plus de trois suggestions par entité dans la liste générale : la file reste variée.
    if focus.is_none() {
        let mut per: HashMap<String, usize> = HashMap::new();
        found.retain(|(_, s)| {
            let ends = [s["source"].as_str().unwrap_or("").to_owned(), s["target"].as_str().unwrap_or("").to_owned()];
            if ends.iter().any(|e| per.get(e).copied().unwrap_or(0) >= 3) {
                return false;
            }
            for e in ends {
                *per.entry(e).or_default() += 1;
            }
            true
        });
    }
    found.truncate(limit);
    found.into_iter().map(|(_, v)| v).collect()
}

/// Les rapprochements de tout un périmètre, avec les noms pour l'affichage.
pub fn suggestions(v: &Vault, space: Option<&str>, limit: usize) -> Result<Value> {
    let mut graph = crate::graph::build(v, space)?;
    rank(&mut graph);
    let domain = crate::spaces::domain(v, space)?;
    let list = suggest(&graph, &refused(v, &domain)?, None, limit);
    let named: Vec<Value> = list
        .into_iter()
        .map(|mut s| {
            for end in ["source", "target"] {
                let node = graph.nodes.get(s[end].as_str().unwrap_or(""));
                s[format!("{end}Node")] = json!(node);
            }
            s
        })
        .collect();
    Ok(json!(named))
}

/// Accepter (avec la relation choisie) ou refuser un rapprochement.
pub fn decide(v: &Vault, space: Option<&str>, a: &Value) -> Result<Value> {
    let (source, target) = (crate::arg(a, "source")?, crate::arg(a, "target")?);
    if a["accept"] == true {
        let kind = crate::arg(a, "kind")?;
        crate::graph::review_link(v, space, &json!({"source": source, "target": target, "kind": kind, "state": "ajouté"}))
    } else if a["undo"] == true {
        crate::graph::review_link(v, space, &json!({"source": source, "target": target, "kind": SUGGESTED, "state": "proposé"}))
    } else {
        crate::graph::review_link(v, space, &json!({"source": source, "target": target, "kind": SUGGESTED, "state": "rejeté"}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detected_names_are_cleaned_or_dropped() {
        assert_eq!(clean("M. Karim Ostel", "PER").as_deref(), Some("Karim Ostel"));
        assert_eq!(clean("Mme Lise Dorval,", "PER").as_deref(), Some("Lise Dorval"));
        assert_eq!(clean("« Rivage »", "ORG").as_deref(), Some("Rivage"));
        assert_eq!(clean("chez Rivage", "ORG").as_deref(), Some("Rivage"));
        assert_eq!(clean("l’ONU", "ORG").as_deref(), Some("ONU"));
        assert_eq!(clean("La Poste", "ORG").as_deref(), Some("La Poste"));
        assert_eq!(clean("Le Mans", "LOC").as_deref(), Some("Le Mans"));
        assert_eq!(clean("L’Oréal", "ORG").as_deref(), Some("L’Oréal"));
        assert_eq!(clean("J. Dupont", "PER").as_deref(), Some("J. Dupont"));
        assert_eq!(clean("Rivage Inc.", "ORG").as_deref(), Some("Rivage Inc."));
        assert_eq!(clean("Lyon.", "LOC").as_deref(), Some("Lyon"));
        assert_eq!(clean("##ine", "PER"), None);
        assert_eq!(clean("Merci", "PER"), None);
        assert_eq!(clean("Lundi", "ORG"), None);
        assert_eq!(clean("paris", "LOC"), None);
        assert_eq!(clean("A", "PER"), None);
        assert_eq!(clean("2025", "ORG"), None);
        // Un nom choisi à la main n'est pas touché.
        assert_eq!(clean("salon Horizon", "EVENT").as_deref(), Some("salon Horizon"));
    }

    #[test]
    fn dates_are_read_with_the_deposit_year() {
        assert_eq!(parse_date("5 décembre 2025", 2024), Some((2025, 12, 5)));
        assert_eq!(parse_date("cinq mars", 2026), Some((2026, 3, 5)));
        assert_eq!(parse_date("1er août", 2026), Some((2026, 8, 1)));
        assert_eq!(parse_date("05/12/25", 2020), Some((2025, 12, 5)));
        assert_eq!(parse_date("2025-12-05", 2020), Some((2025, 12, 5)));
        assert_eq!(parse_date("45/13/2025", 2020), None);
        assert_eq!(ymd(0), (1970, 1, 1));
        assert_eq!(ymd(1_764_892_800), (2025, 12, 5));
    }

    fn note(v: &mut Vault, text: &str, names: &[(&str, &str)]) -> Result<String> {
        let id = v.note(text)?;
        for (name, kind) in names {
            crate::voice::annotate(v, &id, name, kind)?;
        }
        Ok(id)
    }

    #[test]
    fn an_entity_page_gathers_sourced_sentences_dates_and_documents() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        let first = note(&mut v, "Karim Ostel travaille chez Rivage. Il signe le contrat Nacrel le 5 décembre 2025.", &[("Karim Ostel", "PER"), ("Rivage", "ORG")])?;
        let second = note(&mut v, "Réunion avec Karim Ostel et Lise Dorval à Lyon le 12 janvier 2026. Karim Ostel ?", &[("Karim Ostel", "PER"), ("Lise Dorval", "PER"), ("Lyon", "LOC")])?;
        note(&mut v, "Lise Dorval prépare le budget.", &[("Lise Dorval", "PER")])?;
        let data = page(&v, None, "PER:karim ostel")?;
        assert_eq!(data["node"]["label"], "Karim Ostel");
        let docs: Vec<&str> = data["documents"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
        assert_eq!(docs.len(), 2);
        assert!(docs.contains(&first.as_str()) && docs.contains(&second.as_str()));
        let summary = data["summary"].as_array().unwrap();
        assert!(!summary.is_empty());
        // Chaque phrase du résumé cite l'entité et garde sa source ; les questions sont écartées.
        for s in summary {
            assert!(s["text"].as_str().unwrap().contains("Karim Ostel"), "{s}");
            assert!(!s["text"].as_str().unwrap().ends_with('?'));
            assert!(s["cid"].as_i64().is_some() && s["item"].is_string());
        }
        let dates: Vec<&str> = data["timeline"].as_array().unwrap().iter().filter(|t| t["type"] == "date").map(|t| t["date"].as_str().unwrap()).collect();
        assert_eq!(dates, ["2026-01-12"]);
        // Les deux dépôts du jour tiennent sur une ligne.
        let deposits: Vec<&Value> = data["timeline"].as_array().unwrap().iter().filter(|t| t["type"] == "dépôt").collect();
        assert_eq!(deposits.len(), 1);
        assert_eq!(deposits[0]["text"], "2 dépôts");
        assert!(data["relations"].as_array().unwrap().iter().any(|r| r["kind"] == "works" && r["other"]["label"] == "Rivage"));
        assert!(data["neighbors"]["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "PER:karim ostel"));
        assert!(page(&v, None, "PER:personne").is_err());
        assert!(data["duplicates"].as_array().unwrap().is_empty());
        note(&mut v, "K. Ostel rappelle demain.", &[("K. Ostel", "PER")])?;
        let twins = page(&v, None, "PER:karim ostel")?["duplicates"].clone();
        assert_eq!(twins[0]["reason"], "une initiale");
        assert_eq!(twins[0]["other"]["name"], "K. Ostel");
        // Un nom cliqué avec un autre type, ou sous un ancien nom, ouvre la bonne page.
        assert_eq!(page(&v, None, "ORG:karim ostel")?["node"]["id"], "PER:karim ostel");
        crate::people::rename(&mut v, None, "Karim Ostel", "Karim Hostel", "PER", false)?;
        assert_eq!(page(&v, None, "PER:karim ostel")?["node"]["id"], "PER:karim hostel");
        assert_eq!(page(&v, None, "PER:karim hostel")?["aliases"], json!(["Karim Ostel"]));
        Ok(())
    }

    #[test]
    fn repeated_co_citations_become_suggestions_until_refused() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        for text in ["Point Nacrel avec Lise Dorval.", "Lise Dorval a relu le budget de Nacrel.", "Nacrel avance, Lise Dorval valide."] {
            note(&mut v, text, &[("Lise Dorval", "PER"), ("Nacrel", "PROJECT")])?;
        }
        note(&mut v, "Paul Ricard passe lundi. Lise Dorval aussi.", &[("Paul Ricard", "PER"), ("Lise Dorval", "PER")])?;
        let list = suggestions(&v, None, 10)?;
        let list = list.as_array().unwrap();
        let first = &list[0];
        assert_eq!((first["source"].as_str(), first["target"].as_str(), first["kind"].as_str()), (Some("PER:lise dorval"), Some("PROJECT:nacrel"), Some("contributes")));
        assert!(first["reason"].as_str().unwrap().contains("3 dépôts"), "{first}");
        // Une seule co-citation ne suffit pas.
        assert!(!list.iter().any(|s| s["source"] == "PER:paul ricard" || s["target"] == "PER:paul ricard"));
        decide(&v, None, &json!({"source":"PER:lise dorval","target":"PROJECT:nacrel","accept":false}))?;
        assert!(suggestions(&v, None, 10)?.as_array().unwrap().is_empty());
        decide(&v, None, &json!({"source":"PER:lise dorval","target":"PROJECT:nacrel","undo":true}))?;
        assert_eq!(suggestions(&v, None, 10)?.as_array().unwrap().len(), 1);
        // Accepter crée la relation choisie : la paire n'est plus suggérée.
        decide(&v, None, &json!({"source":"PER:lise dorval","target":"PROJECT:nacrel","accept":true,"kind":"contributes"}))?;
        assert!(suggestions(&v, None, 10)?.as_array().unwrap().is_empty());
        let graph = crate::graph::scoped(&v, None)?;
        assert!(graph["edges"].as_array().unwrap().iter().any(|e| e["kind"] == "contributes" && e["status"] == "ajouté"));
        Ok(())
    }

    #[test]
    fn rank_and_path_follow_relations() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut v, _) = Vault::create(dir.path(), "0042")?;
        note(&mut v, "Karim Ostel travaille chez Rivage.", &[("Karim Ostel", "PER"), ("Rivage", "ORG")])?;
        note(&mut v, "Lise Dorval travaille chez Rivage.", &[("Lise Dorval", "PER"), ("Rivage", "ORG")])?;
        let graph = crate::graph::scoped(&v, None)?;
        let rank = |id: &str| graph["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap()["rank"].as_f64().unwrap();
        assert!(rank("ORG:rivage") > rank("PER:karim ostel"));
        let found = path(&v, None, "PER:karim ostel", "PER:lise dorval")?;
        assert_eq!(found["found"], true);
        let labels: Vec<&str> = found["nodes"].as_array().unwrap().iter().map(|n| n["label"].as_str().unwrap()).collect();
        assert_eq!(labels, ["Karim Ostel", "Rivage", "Lise Dorval"]);
        assert!(found["steps"].as_array().unwrap().iter().all(|s| s["kind"] == "works"));
        Ok(())
    }
}



