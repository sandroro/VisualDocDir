//! Requests for the further structure operations of the visual editor
//! (copy, split/merge, meta form, tables and lists, annotations, templates,
//! collections, relation types, lineage). The server only plans.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vdd_core::ops::{self, MetaEdit, TemplateInfo};
use vdd_core::schema_doc::article_alias;
use vdd_core::structure::{self, LinkId, Plan, Resolution};
use vdd_core::schema::BUILTIN_SCHEMAS;
use vdd_core::FragmentId;

use crate::state::State;
use crate::structure_ops::{DeleteImpact, DirParams, LinkResolution, MoveParams};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitParams {
    pub dir: PathBuf,
    pub first: String,
    pub second: String,
    #[serde(default)]
    pub relate: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeParams {
    pub dir: PathBuf,
    /// Missing: all links to the merged fragment are pointed to `dir`.
    pub resolutions: Option<Vec<LinkResolution>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaParams {
    pub dir: PathBuf,
    pub edit: MetaEdit,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationsParams {
    pub dir: PathBuf,
    /// DocDir URIs to add, e.g. `dd:urn:uuid:…?rel=refine`.
    #[serde(default)]
    pub add: Vec<String>,
    /// Entries to remove, as written in the file.
    #[serde(default)]
    pub remove: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationParams {
    pub dir: PathBuf,
    pub text: String,
    #[serde(default)]
    pub item_level: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateParams {
    /// Directory of the template.
    pub template: PathBuf,
    /// Directory the new document is created in.
    pub parent: PathBuf,
    pub alias: String,
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionParams {
    pub dir: PathBuf,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTemplateParams {
    pub dir: PathBuf,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct UrnParams {
    pub urn: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionParams {
    pub dir: PathBuf,
    /// Code of the rule.
    pub code: String,
    pub action: SuggestionAction,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SuggestionAction {
    /// Links the plain IDs of the fragment.
    Link,
    /// No longer shows the hint at this fragment.
    Ignore,
    /// Switches the rule off for the project.
    Off,
}

/// Conversions between tables/lists and split tables/lists.
#[derive(Debug, Clone, Copy)]
pub enum Convert {
    RepairText,
    SplitTable,
    JoinTable,
    SplitList,
    JoinList,
}

/// One field of the meta data form (EDT-009).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    pub key: String,
    pub values: Vec<String>,
    pub pattern: Option<String>,
    pub multiple: bool,
    pub complex: bool,
    pub doc: Option<String>,
    /// Current value (YAML as JSON), `null` if not set.
    pub value: serde_json::Value,
}

/// A schema that can be used in the fragment's document.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormSchema {
    pub prefix: String,
    pub namespace: String,
    /// Declared in `default.xml.attrs.do` (SCH-003).
    pub declared: bool,
    /// Root of the schema document (SCH-007), if loaded.
    pub doc_urn: Option<String>,
    pub doc_dir: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaForm {
    pub fields: Vec<FormField>,
    pub schemas: Vec<FormSchema>,
    pub item_type: Option<String>,
    pub classes: Vec<String>,
    pub meta_file: Option<String>,
    /// Views used anywhere in the workspace, for the `view` field.
    pub views: Vec<String>,
    /// Values of the `type` field: from the fragment types of the
    /// configuration folders and from the workspace (SCH-009).
    pub types: Vec<TypeSuggestion>,
}

/// A value of the meta field `type` and the schemas its elements use.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeSuggestion {
    pub value: String,
    /// Name of a fragment type that sets this value, if any.
    pub name: Option<String>,
    /// Schema prefixes used by elements of this type (e.g. `req`).
    pub schemas: Vec<String>,
}

/// Relation types of DocDir and VisualDocDir offered first (REF-004).
const RELATION_TYPES: &[&str] = &["see", "refine", "implement", "verify", "test", "use", "apply", "describe", "contain", "split-from"];

impl State {
    pub fn plan_copy(&self, p: &MoveParams) -> Result<Plan, String> {
        ops::plan_copy(&self.ws, self.fragment_at(&p.dir)?, self.fragment_at(&p.anchor)?, p.placement).map_err(|e| self.localize_ops(e))
    }

    pub fn plan_split(&self, p: &SplitParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        ops::plan_split(&self.ws, id, &p.first, &p.second, p.relate, Some(self.lineage_file(&p.dir))).map_err(|e| self.localize_ops(e))
    }

    /// Links to the fragment after `dir`, which a merge removes (LIN-002).
    pub fn merge_impact(&self, p: &DirParams) -> Result<DeleteImpact, String> {
        let id = self.fragment_at(&p.dir)?;
        let f = self.ws.get(id);
        let parent = f.parent.ok_or_else(|| self.localize_ops("there is no following fragment to merge".into()))?;
        let sib = &self.ws.get(parent).children;
        let next = sib
            .iter()
            .position(|c| *c == id)
            .and_then(|i| sib.get(i + 1))
            .ok_or_else(|| self.localize_ops("there is no following fragment to merge".into()))?;
        self.delete_impact(&DirParams { dir: self.ws.get(*next).dir.clone() })
    }

    pub fn plan_merge(&self, p: &MergeParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        let res: Option<Vec<(LinkId, Resolution)>> =
            p.resolutions.as_ref().map(|r| r.iter().map(|x| (x.id.clone(), x.resolution.clone())).collect());
        ops::plan_merge(&self.ws, id, res.as_deref(), Some(self.lineage_file(&p.dir))).map_err(|e| self.localize_ops(e))
    }

    pub fn plan_meta(&self, p: &MetaParams) -> Result<Plan, String> {
        ops::plan_meta(&self.ws, self.fragment_at(&p.dir)?, &p.edit).map_err(|e| self.localize_ops(e))
    }

    pub fn plan_relations(&self, p: &RelationsParams) -> Result<Plan, String> {
        ops::plan_relations(&self.ws, self.fragment_at(&p.dir)?, &p.add, &p.remove).map_err(|e| self.localize_ops(e))
    }

    pub fn plan_annotation(&self, p: &AnnotationParams) -> Result<Plan, String> {
        let author = ops::git_user(&p.dir);
        ops::plan_annotation(&self.ws, self.fragment_at(&p.dir)?, &p.text, p.item_level, author.as_deref()).map_err(|e| self.localize_ops(e))
    }

    /// Solves or switches off a suggestion (CHK-007).
    pub fn plan_suggestion(&self, p: &SuggestionParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        match p.action {
            SuggestionAction::Link => vdd_core::inspect::plan_link_ids(&self.ws, id, None),
            SuggestionAction::Ignore => vdd_core::inspect::plan_switch_off(&self.ws, id, &p.code, false),
            SuggestionAction::Off => vdd_core::inspect::plan_switch_off(&self.ws, id, &p.code, true),
        }
        .map_err(|e| self.localize_ops(e))
    }

    pub fn plan_table_list(&self, p: &DirParams, c: Convert) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        let lineage = Some(self.lineage_file(&p.dir));
        match c {
            Convert::RepairText => ops::plan_repair_text(&self.ws, id),
            Convert::SplitTable => ops::plan_split_table(&self.ws, id),
            Convert::JoinTable => ops::plan_join_table(&self.ws, id, lineage),
            Convert::SplitList => ops::plan_split_list(&self.ws, id),
            Convert::JoinList => ops::plan_join_list(&self.ws, id, lineage),
        }
        .map_err(|e| self.localize_ops(e))
    }

    /// Project templates live in `.vdd/templates` of the repository (SCH-006).
    fn project_templates(&self, dir: &Path) -> PathBuf {
        self.lineage_file(dir).with_file_name("templates")
    }

    /// Templates of the configuration folders: project, included, personal,
    /// shipped (SCH-005, SCH-006, SCH-008).
    pub fn templates(&self) -> Vec<TemplateInfo> {
        let mut out: Vec<TemplateInfo> = Vec::new();
        for c in self.configs() {
            for t in vdd_core::config::templates(&c) {
                if !out.iter().any(|x| x.dir == t.dir) {
                    out.push(t);
                }
            }
        }
        out
    }

    pub fn plan_from_template(&self, p: &TemplateParams) -> Result<Plan, String> {
        let t = self
            .templates()
            .into_iter()
            .find(|t| t.dir == p.template)
            .ok_or_else(|| format!("{}: {}", if self.de() { "Vorlage nicht gefunden" } else { "template not found" }, p.template.display()))?;
        ops::plan_from_template(&t, &p.parent, &p.alias, &p.title).map_err(|e| self.localize_ops(e))
    }

    pub fn plan_new_collection(&self, p: &CollectionParams) -> Result<Plan, String> {
        ops::plan_new_collection(&p.dir, &p.name).map_err(|e| self.localize_ops(e))
    }

    pub fn plan_save_template(&self, p: &SaveTemplateParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        ops::plan_save_template(&self.ws, id, &self.project_templates(&p.dir), &p.name, &p.description).map_err(|e| self.localize_ops(e))
    }

    /// Known relation types first, then those used in the workspace (REF-004).
    pub fn relation_types(&self) -> Vec<String> {
        let mut out: Vec<String> = RELATION_TYPES.iter().map(|s| s.to_string()).collect();
        let mut used: Vec<String> = Vec::new();
        for f in &self.ws.fragments {
            for l in f.relations.iter().chain(&f.links) {
                if let Some(r) = l.uri.rel() {
                    if !out.iter().chain(&used).any(|x| x == r) {
                        used.push(r.to_string());
                    }
                }
            }
        }
        used.sort();
        out.extend(used);
        out
    }

    /// Lineage log files of the workspace folders (LIN-001).
    pub(crate) fn lineage_logs(&self) -> Vec<String> {
        let mut files: Vec<PathBuf> = self.folders.iter().map(|f| self.lineage_file(f)).collect();
        files.extend(self.ws.roots.iter().map(|r| self.lineage_file(r)));
        files.sort();
        files.dedup();
        files.iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect()
    }

    /// Lineage entries mentioning a URN (LIN-005).
    pub fn lineage_of(&self, p: &UrnParams) -> Result<Vec<serde_json::Value>, String> {
        Ok(self
            .lineage_logs()
            .iter()
            .flat_map(|log| log.lines().filter(|l| l.contains(&p.urn)).filter_map(|l| serde_json::from_str(l).ok()).collect::<Vec<_>>())
            .collect())
    }

    /// Namespace prefixes declared for `dir` (`default.xml.attrs.do` here or above).
    fn declared_prefixes(&self, dir: &Path) -> Vec<String> {
        dir.ancestors()
            .filter_map(|a| std::fs::read_to_string(a.join("default.xml.attrs.do")).ok())
            .flat_map(|t| {
                t.split("xmlns:")
                    .skip(1)
                    .filter_map(|rest| rest.split_once('=').map(|(p, _)| p.to_string()))
                    .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_'))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Fields and schemas for the meta data form of a fragment (EDT-009, SCH-004).
    pub fn meta_form(&self, p: &DirParams) -> Result<MetaForm, String> {
        let id = self.fragment_at(&p.dir)?;
        let f = self.ws.get(id);
        let declared = self.declared_prefixes(&f.dir);
        let used: Vec<String> = f
            .meta
            .keys()
            .filter_map(|k| k.as_str()?.split_once(':').map(|x| x.0.to_string()))
            .collect();
        let value_of = |key: &str| {
            f.meta
                .iter()
                .find(|(k, _)| k.as_str() == Some(key))
                .and_then(|(_, v)| serde_json::to_value(v).ok())
                .unwrap_or(serde_json::Value::Null)
        };
        let fields = self
            .schema
            .fields
            .values()
            .filter(|d| match d.key.split_once(':') {
                None => true,
                Some((prefix, _)) => declared.iter().chain(&used).any(|x| x == prefix),
            })
            .map(|d| FormField {
                key: d.key.clone(),
                values: d.values.clone(),
                pattern: d.pattern.clone(),
                multiple: d.multiple,
                complex: d.complex,
                doc: d.doc.clone(),
                value: value_of(&d.key),
            })
            .collect();
        let schemas = self
            .schema
            .namespaces
            .iter()
            .map(|(prefix, ns)| {
                let doc = BUILTIN_SCHEMAS
                    .iter()
                    .find(|b| b.prefix == prefix)
                    .and_then(|b| self.ws.fragments.iter().find(|x| x.is_article() && x.alias == article_alias(b)));
                FormSchema {
                    prefix: prefix.clone(),
                    namespace: ns.clone(),
                    declared: declared.contains(prefix),
                    doc_urn: doc.and_then(|d| d.urn.clone()),
                    doc_dir: doc.map(|d| d.dir.clone()),
                }
            })
            .collect();
        let mut views: Vec<String> = self.ws.fragments.iter().flat_map(|x| x.meta_list("view")).collect();
        views.sort();
        views.dedup();
        Ok(MetaForm {
            fields,
            schemas,
            item_type: f.item_type.clone(),
            classes: f.classes.clone(),
            meta_file: f.meta_file.clone(),
            views,
            types: self.type_suggestions(),
        })
    }

    /// Values of `type` with the schemas their elements use: fragment types
    /// first (their names as labels), then values found in the workspace.
    pub(crate) fn type_suggestions(&self) -> Vec<TypeSuggestion> {
        fn add(out: &mut Vec<TypeSuggestion>, value: &str, name: Option<&str>, keys: &mut dyn Iterator<Item = String>) {
            let i = match out.iter().position(|s| s.value == value) {
                Some(i) => i,
                None => {
                    out.push(TypeSuggestion { value: value.to_string(), name: None, schemas: Vec::new() });
                    out.len() - 1
                }
            };
            if out[i].name.is_none() {
                out[i].name = name.map(str::to_string);
            }
            for k in keys {
                if let Some((p, _)) = k.split_once(':') {
                    if !p.starts_with('@') && !out[i].schemas.iter().any(|x| x == p) {
                        out[i].schemas.push(p.to_string());
                    }
                }
            }
        }
        let mut out: Vec<TypeSuggestion> = Vec::new();
        for t in self.all_fragment_types() {
            if let Some(v) = t.meta.get("type").and_then(|v| v.as_str()) {
                add(&mut out, v, Some(&t.name), &mut t.meta.keys().cloned().chain(t.ask.iter().cloned()));
            }
        }
        for f in &self.ws.fragments {
            if let Some(v) = f.meta_str("type") {
                add(&mut out, v, None, &mut f.meta.keys().filter_map(|k| k.as_str().map(str::to_string)));
            }
        }
        out
    }

    /// Declares a schema namespace for the document of `dir` (SCH-003).
    pub fn plan_declare_schema(&self, p: &DeclareParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        let article = self.ws.article_of(id).unwrap_or(id);
        let root = self.ws.get(article).dir.clone();
        let ns = self
            .schema
            .namespaces
            .get(&p.prefix)
            .ok_or_else(|| format!("{} '{}'", if self.de() { "unbekanntes Schema" } else { "unknown schema" }, p.prefix))?;
        let file = root.join("default.xml.attrs.do");
        let line = format!("echo 'xmlns:{}=\"{}\"'\n", p.prefix, ns);
        let mut plan = Plan::default();
        match std::fs::read_to_string(&file) {
            Ok(old) => {
                let start = old.len();
                let prefix = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
                plan.edits.push(structure::TextEdit {
                    path: file.clone(),
                    start: end_pos(&old, start),
                    end: end_pos(&old, start),
                    new_text: format!("{prefix}{line}"),
                });
            }
            Err(_) => plan.creates.push(structure::CreateFile { path: file, text: Some(line), data: None }),
        }
        plan.focus = Some(self.ws.get(id).dir.clone());
        Ok(plan)
    }

    /// German messages for the planning errors of `vdd_core::ops`.
    pub(crate) fn localize_ops(&self, e: String) -> String {
        if !self.de() {
            return e;
        }
        // Checks before executing a plan (NFR-002, vdd_core::transact).
        for (en, de) in [
            ("the file has changed since the operation was planned: ", "Die Datei hat sich seit der Planung geändert – bitte erneut ausführen: "),
            ("overlapping edits in ", "Überlappende Änderungen in "),
            ("does not exist (any more): ", "Existiert nicht (mehr): "),
            ("already exists: ", "Existiert bereits: "),
            ("a directory is in the way: ", "Ein Verzeichnis steht im Weg: "),
            ("cannot read ", "Nicht lesbar: "),
            ("not valid JSON: ", "Kein gültiges JSON: "),
            ("this rule cannot be switched off: ", "Diese Regel lässt sich nicht abschalten: "),
            ("the document is not in a Git repository", "Das Dokument liegt in keinem Git-Repository"),
            ("the fragment has no name.txt", "Das Element hat keine name.txt"),
        ] {
            if let Some(rest) = e.strip_prefix(en) {
                return format!("{de}{rest}");
            }
        }
        if let Some(rest) = e.strip_prefix("reference label '") {
            let l = rest.split('\'').next().unwrap_or("");
            return format!("Das Referenzlabel '{l}' ist in beiden Texten unterschiedlich definiert; bitte zuerst angleichen.");
        }
        if let Some(rest) = e.strip_prefix("invalid alias '") {
            return format!("Ungültiger Alias '{}", rest);
        }
        if e.ends_with("already exists") || e.contains("already contains a flake.nix") {
            return format!("Existiert bereits: {}", e.trim_start_matches('\'').split('\'').next().unwrap_or(&e));
        }
        if let Some(rest) = e.strip_prefix("the document '") {
            if let Some(alias) = rest.strip_suffix("' is already registered in the collection") {
                return format!("Das Dokument '{alias}' ist bereits in der Collection eingetragen.");
            }
        }
        if let Some(rest) = e.strip_prefix("no collection (flake.nix maintained by VisualDocDir) above ") {
            return format!("Keine Collection (von VisualDocDir gepflegte flake.nix) über {rest}. Bitte zuerst eine Collection anlegen.");
        }
        if e.contains("is not maintained by VisualDocDir") {
            return "Die flake.nix wird nicht von VisualDocDir gepflegt (Markierung `# vdd:documents:end` fehlt). Bitte eine Collection mit VisualDocDir anlegen.".into();
        }
        if let Some(rest) = e.strip_prefix("flake.nix already contains the import '") {
            return format!("Die flake.nix enthält den Import '{} bereits.", rest);
        }
        let de = match e.as_str() {
            "the document root cannot be copied" => "Die Dokumentwurzel kann nicht kopiert werden.",
            "only Markdown texts can be split" => "Nur Markdown-Texte können geteilt werden.",
            "nothing to split: both parts need text" => "Beide Teile brauchen Text – Cursor zwischen zwei Absätze setzen.",
            "the fragment has no URN" => "Das Element hat keine URN (name.txt fehlt).",
            "there is no following fragment to merge" => "Es gibt kein folgendes Element zum Zusammenführen.",
            "only Markdown texts can be merged" => "Nur Markdown-Texte können zusammengeführt werden.",
            "the following fragment has subfragments" => "Das folgende Element hat Unterelemente und kann nicht zusammengeführt werden.",
            "meta.json cannot be edited in the form; please edit the file" => "meta.json kann im Formular nicht bearbeitet werden; bitte die Datei bearbeiten.",
            "the comment is empty" => "Der Kommentar ist leer.",
            "the fragment already has subfragments" => "Das Element hat bereits Unterelemente.",
            "the fragment has no content" => "Das Element hat keinen Inhalt.",
            "the text is not a single Markdown table" => "Der Text besteht nicht nur aus einer Markdown-Tabelle.",
            "only CSV and Markdown tables can be split" => "Nur CSV- und Markdown-Tabellen können geteilt werden.",
            "the table has no rows" => "Die Tabelle hat keine Zeilen.",
            "the fragment is not a split table" => "Das Element ist keine geteilte Tabelle.",
            "the table text contains more than the table" => "Der Text enthält mehr als die Tabelle.",
            "all subfragments must be table rows" => "Alle Unterelemente müssen Tabellenzeilen sein.",
            "only Markdown texts contain lists" => "Nur Markdown-Texte enthalten Listen.",
            "the text does not end with a bullet list" => "Der Text endet nicht mit einer Aufzählung.",
            "nested lists cannot be split" => "Verschachtelte Listen können nicht geteilt werden.",
            "the fragment is not a split list" => "Das Element ist keine geteilte Liste.",
            "all subfragments must be list items" => "Alle Unterelemente müssen Listenelemente sein.",
            _ => return self.localize(e),
        };
        de.to_string()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclareParams {
    pub dir: PathBuf,
    pub prefix: String,
}

fn end_pos(text: &str, byte: usize) -> vdd_core::links::Pos {
    let before = &text[..byte];
    let line = before.matches('\n').count() as u32;
    let start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    vdd_core::links::Pos { line, col_utf16: before[start..].encode_utf16().count() as u32, byte }
}

/// Converts the names of a document to one naming style (STR-013).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestyleParams {
    pub dir: PathBuf,
    /// `short` or `words`; without: the document's own style.
    #[serde(default)]
    pub style: Option<String>,
}

/// Renames of a restyle with the style used.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestylePlan {
    pub plan: Plan,
    pub style: vdd_core::alias_style::AliasStyle,
}

impl State {
    pub fn plan_restyle(&self, p: &RestyleParams) -> Result<RestylePlan, String> {
        use vdd_core::alias_style::AliasStyle;
        let id = self.fragment_at(&p.dir)?;
        let article = self.ws.article_of(id).unwrap_or(self.ws.get(id).root);
        let style = match p.style.as_deref() {
            Some("short") => Some(AliasStyle::Short),
            Some("words") => Some(AliasStyle::Words),
            _ => None,
        };
        let (plan, style) = vdd_core::alias_style::plan_restyle(&self.ws, article, style).map_err(|e| {
            if self.de() && e.starts_with("the document has no clear") {
                "Das Dokument hat keinen eindeutigen Namensstil; bitte einen wählen.".into()
            } else {
                e
            }
        })?;
        Ok(RestylePlan { plan, style })
    }
}

/// Set up an import (IMP-005) in the collection whose `flake.nix` is in `root`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportParams {
    pub root: PathBuf,
    #[serde(flatten)]
    pub spec: vdd_core::import::ImportSpec,
}

impl State {
    pub fn plan_import(&self, p: &ImportParams) -> Result<Plan, String> {
        vdd_core::import::plan_import(&p.root, &p.spec).map_err(|e| self.localize_ops(e))
    }

    /// Import frames in the workspace folders (IMP-001).
    pub fn imports(&self) -> Vec<vdd_core::import::ImportFrame> {
        self.folders.iter().flat_map(|f| vdd_core::import::find_imports(f)).collect()
    }
}

/// Registration of a document in its collection (STR-017).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDirParams {
    /// A directory or file of the document.
    pub dir: PathBuf,
}

impl State {
    /// The top-level article containing `dir`.
    fn document_article(&self, dir: &Path) -> Result<FragmentId, String> {
        let id = match self.ws.fragment_of_file(dir) {
            Some(id) if !dir.is_dir() => id,
            _ => self.fragment_at(dir)?,
        };
        let mut article = self.ws.article_of(id).unwrap_or(self.ws.root_fragments[self.ws.get(id).root]);
        while let Some(outer) = self.ws.get(article).parent.and_then(|p| self.ws.article_of(p)) {
            article = outer;
        }
        Ok(article)
    }

    /// Whether the document can be built in its collection; `null` outside
    /// a collection maintained by VisualDocDir.
    pub fn registration(&self, p: &DocumentDirParams) -> Result<Option<vdd_core::ops::Registration>, String> {
        let a = self.ws.get(self.document_article(&p.dir)?);
        Ok(vdd_core::ops::registration(&a.dir, &a.alias))
    }

    /// Registers the document in the collection's `flake.nix`.
    pub fn plan_register_document(&self, p: &DocumentDirParams) -> Result<Plan, String> {
        let article = self.document_article(&p.dir)?;
        vdd_core::ops::plan_register_document(&self.ws, article).map_err(|e| self.localize_ops(e))
    }
}
