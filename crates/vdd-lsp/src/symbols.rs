//! Workspace symbol search over all fragments with filters (REF-012).
//!
//! Query syntax (all parts must match, case-insensitive):
//! - `kind:<kind>` – element kind (`section`, `figure`, `table`, … or the
//!   German label, e.g. `kind:abbildung`),
//! - `doc:<alias>` – document (article) alias,
//! - `<meta key>=<value>` – meta field, e.g. `type=requirement`,
//!   `req:status=draft`,
//! - any other word – contained in name, alias path or URN.

use lsp_types as lsp;
use vdd_core::naming::{self, element_kind, ElementKind};

use crate::state::State;

const MAX_RESULTS: usize = 500;

enum Filter {
    Kind(String),
    Doc(String),
    Meta(String, String),
    Text(String),
}

fn parse(query: &str) -> Vec<Filter> {
    query
        .split_whitespace()
        .map(|tok| {
            if let Some(k) = tok.strip_prefix("kind:") {
                Filter::Kind(k.to_lowercase())
            } else if let Some(d) = tok.strip_prefix("doc:") {
                Filter::Doc(d.to_lowercase())
            } else if let Some((k, v)) = tok.split_once('=') {
                Filter::Meta(k.to_string(), v.to_lowercase())
            } else {
                Filter::Text(tok.to_lowercase())
            }
        })
        .collect()
}

fn kind_matches(kind: ElementKind, wanted: &str) -> bool {
    let id = serde_json::to_value(kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    id.starts_with(wanted)
        || kind.label("de").to_lowercase().starts_with(wanted)
        || kind.label("en").to_lowercase().starts_with(wanted)
}

fn symbol_kind(kind: ElementKind) -> lsp::SymbolKind {
    match kind {
        ElementKind::Document => lsp::SymbolKind::FILE,
        ElementKind::Section => lsp::SymbolKind::NAMESPACE,
        ElementKind::Text => lsp::SymbolKind::STRING,
        ElementKind::Figure | ElementKind::Image | ElementKind::Diagram => lsp::SymbolKind::OBJECT,
        ElementKind::Table | ElementKind::TableRow => lsp::SymbolKind::ARRAY,
        ElementKind::ListItem => lsp::SymbolKind::ENUM_MEMBER,
        ElementKind::Reference => lsp::SymbolKind::INTERFACE,
        ElementKind::Generated | ElementKind::Unknown => lsp::SymbolKind::NULL,
    }
}

impl State {
    /// Fragments matching the query, in document order.
    pub fn workspace_symbol_ids(&self, query: &str) -> Vec<vdd_core::FragmentId> {
        let filters = parse(query);
        self.ws
            .fragments
            .iter()
            .filter(|f| {
                let kind = element_kind(f);
                let name = naming::display_name(f);
                let alias_path = self.ws.alias_path(f.id);
                let doc = self.ws.article_of(f.id).map(|a| self.ws.get(a).alias.to_lowercase()).unwrap_or_default();
                let haystack = format!("{name} {alias_path} {}", f.urn.as_deref().unwrap_or("")).to_lowercase();
                filters.iter().all(|flt| match flt {
                    Filter::Kind(k) => kind_matches(kind, k),
                    Filter::Doc(d) => doc == *d,
                    Filter::Meta(k, v) => f.meta_list(k).iter().any(|x| x.to_lowercase() == *v),
                    Filter::Text(t) => haystack.contains(t.as_str()),
                })
            })
            .map(|f| f.id)
            .collect()
    }

    pub fn workspace_symbols(&self, query: &str) -> Vec<lsp::WorkspaceSymbol> {
        let mut out = Vec::new();
        for id in self.workspace_symbol_ids(query) {
            let f = self.ws.get(id);
            let kind = element_kind(f);
            let name = naming::display_name(f);
            let alias_path = self.ws.alias_path(f.id);
            let Some(location) = self.fragment_location(f.id) else { continue };
            out.push(lsp::WorkspaceSymbol {
                name,
                kind: symbol_kind(kind),
                tags: None,
                container_name: Some(format!("{} · {alias_path}", kind.label(&self.lang))),
                location: lsp::OneOf::Left(location),
                data: None,
            });
            if out.len() >= MAX_RESULTS {
                break;
            }
        }
        out
    }
}
