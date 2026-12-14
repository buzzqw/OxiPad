//! Righe della «Lista delle funzioni» come `ui/function_list.py` di
//! upstream: albero per livelli oppure gruppi per tipo, filtro e
//! ordine alfabetico.

/// Una voce da elencare.
#[derive(Debug, Clone)]
pub struct Symbol {
    pub level: u8,
    pub kind: String,
    pub label: String,
}

/// Una riga del pannello: `index` è la voce, `None` un titolo di gruppo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub index: Option<usize>,
    pub depth: u8,
    pub text: String,
}

struct Node {
    index: Option<usize>,
    text: String,
    level: u8,
    children: Vec<Node>,
}

fn leaf(index: usize, symbol: &Symbol) -> Node {
    Node {
        index: Some(index),
        text: symbol.label.clone(),
        level: symbol.level,
        children: Vec::new(),
    }
}

/// Etichetta italiana del tipo di simbolo (i preset upstream usano
/// nomi inglesi: `function`, `class`, …). I tipi ignoti restano grezzi.
#[must_use]
pub fn kind_label(kind: &str) -> String {
    // Le varianti con asterisco (`part*`, `section*`) restano distinte.
    let (base, starred) = match kind.strip_suffix('*') {
        Some(base) => (base, true),
        None => (kind, false),
    };
    let label = match base {
        "function" => "funzione",
        "class" | "class/struct" => "classe",
        "method" => "metodo",
        "async def" => "def asincrona",
        "async function" => "funzione asincrona",
        "js function" => "funzione",
        "variable" | "var" => "variabile",
        "property" => "proprietà",
        "interface" => "interfaccia",
        "enum" => "enumerazione",
        "struct" => "struttura",
        "impl" => "implementazione",
        "namespace" => "spazio nomi",
        "module" => "modulo",
        "package" => "pacchetto",
        "object" => "oggetto",
        "procedure" | "subroutine" => "procedura",
        "const" => "costante",
        "const/static" => "costanti",
        "macro" => "macro",
        "lambda" => "lambda",
        "delegate" => "delegato",
        "extension" => "estensione",
        "protocol" => "protocollo",
        "type" => "tipo",
        "generic" => "generico",
        "key" => "chiave",
        "selector" => "selettore",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "titolo",
        "part" | "part*" => "parte",
        "chapter" | "chapter*" => "capitolo",
        "section" | "section*" => "sezione",
        "subsection" | "subsection*" => "sottosezione",
        "subsubsection" | "subsubsection*" => "sottosottosezione",
        "environment" => "ambiente",
        "command" => "comando",
        "table" => "tabella",
        "view" => "vista",
        "trigger" => "trigger",
        "trait" => "trait",
        other => other,
    };
    if starred {
        format!("{label}*")
    } else {
        label.to_string()
    }
}

fn header(text: &str, children: Vec<Node>) -> Node {
    Node {
        index: None,
        text: format!("— {} —", kind_label(text).to_uppercase()),
        level: 0,
        children,
    }
}

fn tree(symbols: &[Symbol], grouped: bool) -> Vec<Node> {
    let mut roots: Vec<Node> = Vec::new();
    if grouped {
        let mut kinds: Vec<(&str, Vec<Node>)> = Vec::new();
        for (index, symbol) in symbols.iter().enumerate() {
            let node = leaf(index, symbol);
            match kinds.iter_mut().find(|(kind, _)| *kind == symbol.kind) {
                Some((_, nodes)) => nodes.push(node),
                None => kinds.push((&symbol.kind, vec![node])),
            }
        }
        return kinds
            .into_iter()
            .map(|(kind, nodes)| header(kind, nodes))
            .collect();
    }
    fn close(stack: &mut Vec<Node>, roots: &mut Vec<Node>, level: u8) {
        while stack.last().is_some_and(|node| node.level >= level) {
            let Some(node) = stack.pop() else { break };
            match stack.last_mut() {
                Some(parent) => parent.children.push(node),
                None => roots.push(node),
            }
        }
    }
    let mut stack: Vec<Node> = Vec::new();
    let mut flat = Vec::new();
    for (index, symbol) in symbols.iter().enumerate() {
        if symbol.level == 0 {
            flat.push(leaf(index, symbol));
            continue;
        }
        close(&mut stack, &mut roots, symbol.level);
        stack.push(leaf(index, symbol));
    }
    close(&mut stack, &mut roots, 0);
    if !flat.is_empty() {
        roots.push(header("Comandi / Ambienti", flat));
    }
    roots
}

/// Resta ciò che corrisponde, con i suoi antenati.
fn keep(node: &mut Node, filter: &str) -> bool {
    node.children.retain_mut(|child| keep(child, filter));
    !node.children.is_empty() || node.text.to_lowercase().contains(filter)
}

fn sort(nodes: &mut [Node]) {
    nodes.sort_by_key(|node| node.text.to_lowercase());
    for node in nodes {
        sort(&mut node.children);
    }
}

fn walk(nodes: Vec<Node>, depth: u8, rows: &mut Vec<Row>) {
    for node in nodes {
        rows.push(Row {
            index: node.index,
            depth,
            text: node.text,
        });
        walk(node.children, depth.saturating_add(1), rows);
    }
}

pub fn rows(symbols: &[Symbol], grouped: bool, filter: &str, sorted: bool) -> Vec<Row> {
    let mut nodes = tree(symbols, grouped);
    if !filter.is_empty() {
        let filter = filter.to_lowercase();
        nodes.retain_mut(|node| keep(node, &filter));
    }
    if sorted {
        sort(&mut nodes);
    }
    let mut rows = Vec::new();
    walk(nodes, 0, &mut rows);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(level: u8, kind: &str, label: &str) -> Symbol {
        Symbol {
            level,
            kind: kind.into(),
            label: label.into(),
        }
    }

    fn shown(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| format!("{}{}", "·".repeat(row.depth.into()), row.text))
            .collect()
    }

    #[test]
    fn levels_nest_and_the_filter_keeps_the_ancestors() {
        let symbols = [
            symbol(1, "h1", "Zeta"),
            symbol(3, "h3", "beta"),
            symbol(1, "h1", "Alfa"),
            symbol(0, "command", "mio"),
        ];
        assert_eq!(
            shown(&rows(&symbols, false, "", false)),
            ["Zeta", "·beta", "Alfa", "— COMANDI / AMBIENTI —", "·mio"]
        );
        assert_eq!(
            shown(&rows(&symbols, false, "BET", false)),
            ["Zeta", "·beta"]
        );
        assert_eq!(
            shown(&rows(&symbols, false, "", true)),
            ["Alfa", "Zeta", "·beta", "— COMANDI / AMBIENTI —", "·mio"]
        );
    }

    #[test]
    fn flat_languages_group_by_kind() {
        let symbols = [
            symbol(0, "function", "b"),
            symbol(0, "class", "C"),
            symbol(0, "function", "a"),
        ];
        assert_eq!(
            shown(&rows(&symbols, true, "", false)),
            ["— FUNZIONE —", "·b", "·a", "— CLASSE —", "·C"]
        );
        assert_eq!(
            shown(&rows(&symbols, true, "", true)),
            ["— CLASSE —", "·C", "— FUNZIONE —", "·a", "·b"]
        );
        assert_eq!(rows(&symbols, true, "a", false)[1].index, Some(2));
        // Le varianti con asterisco restano etichette distinte.
        assert_eq!(kind_label("part*"), "parte*");
        assert_eq!(kind_label("section*"), "sezione*");
    }
}
