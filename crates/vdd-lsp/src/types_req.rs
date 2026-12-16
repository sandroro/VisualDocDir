//! Configuration folders, fragment types and the create dialog
//! (`vdd/newFragmentForm`, `vdd/fragmentTypes`, `vdd/planSaveType`;
//! SCH-008, SCH-009, STR-015). The server only plans.
//!
//! dd:urn:uuid:d4ad5296-01a5-4192-993c-579cc8399180?rel=implement

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vdd_core::config::{self, Config, Origin, TypeInfo};
use vdd_core::ops;
use vdd_core::structure::{self, Placement, Plan};

use crate::ops_req::FormField;
use crate::state::State;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormParams {
    /// Directory of the anchor fragment.
    pub dir: PathBuf,
    pub placement: Placement,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTypeParams {
    pub dir: PathBuf,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// A fragment type as the create dialog shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeForm {
    pub name: String,
    pub description: String,
    /// `section`, `text` or empty (as the menu entry chose).
    pub kind: String,
    pub origin: Origin,
    pub dir: PathBuf,
    /// Fields to fill, with the type's defaults.
    pub fields: Vec<FormField>,
}

/// Everything the create dialog needs (STR-015).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewFragmentForm {
    /// ID of the new fragment on a numbered level (without `!`), else null.
    pub id: Option<String>,
    /// Fields as in the neighbour (default, "Wie Nachbarelement").
    pub neighbour: Vec<FormField>,
    pub types: Vec<TypeForm>,
    /// Where the project's own types are saved (`.vdd/types`).
    pub types_dir: PathBuf,
    /// Problems with the configuration folders (localized).
    pub warnings: Vec<String>,
}

impl State {
    /// Repository root of `dir` (nearest `.git`), else its workspace folder.
    pub(crate) fn repo_of(&self, dir: &Path) -> PathBuf {
        config::repo_root(dir)
            .or_else(|| self.folders.iter().find(|f| dir.starts_with(f)).cloned())
            .unwrap_or_else(|| dir.to_path_buf())
    }

    /// Configuration folders for `dir` (SCH-008).
    pub(crate) fn config_for(&self, dir: &Path) -> Config {
        config::resolve(&self.repo_of(dir), &self.config_dirs, &self.template_dirs)
    }

    /// Configurations of all workspace folders (builtin only without folders).
    pub(crate) fn configs(&self) -> Vec<Config> {
        if self.folders.is_empty() {
            return vec![config::resolve(Path::new(""), &[], &self.template_dirs)];
        }
        self.folders.iter().map(|f| self.config_for(f)).collect()
    }

    /// Fragment types available at `dir` (SCH-009).
    pub fn fragment_types(&self, dir: &Path) -> Vec<TypeInfo> {
        config::types(&self.config_for(dir))
    }

    /// Fragment types of all workspace folders (for meta data suggestions).
    pub fn all_fragment_types(&self) -> Vec<TypeInfo> {
        let mut out: Vec<TypeInfo> = Vec::new();
        for c in self.configs() {
            for t in config::types(&c) {
                if !out.iter().any(|x| x.dir == t.dir) {
                    out.push(t);
                }
            }
        }
        out
    }

    /// German text for the warnings of `vdd_core::config`.
    fn localize_config(&self, w: &str) -> String {
        if !self.de() {
            return w.to_string();
        }
        if let Some(rest) = w.strip_prefix("configuration folder not found: ") {
            return format!("Konfigurationsordner nicht gefunden: {rest}");
        }
        if let Some((file, rest)) = w.split_once(": only local folders are allowed, not ") {
            return format!("{file}: nur lokale Ordner sind erlaubt, nicht {rest}");
        }
        w.to_string()
    }

    /// A form field for `key` with the schema's choices (EDT-009) and a value.
    pub(crate) fn form_field(&self, key: &str, value: serde_json::Value) -> FormField {
        match self.schema.fields.get(key) {
            Some(d) => FormField {
                key: key.to_string(),
                values: d.values.clone(),
                pattern: d.pattern.clone(),
                multiple: d.multiple,
                complex: d.complex,
                doc: d.doc.clone(),
                value,
            },
            None => FormField { key: key.to_string(), values: Vec::new(), pattern: None, multiple: false, complex: false, doc: None, value },
        }
    }

    /// Fields, types and the suggested ID for the create dialog (STR-015).
    pub fn new_fragment_form(&self, p: &FormParams) -> Result<NewFragmentForm, String> {
        let anchor = self.fragment_at(&p.dir)?;
        let neighbour = structure::neighbour_fields(&self.ws, anchor, p.placement)
            .map_err(|e| self.localize(e))?
            .into_iter()
            .map(|(k, v)| self.form_field(&k, v))
            .collect();
        let id = structure::suggested_id(&self.ws, anchor, p.placement).map_err(|e| self.localize(e))?;
        let cfg = self.config_for(&p.dir);
        let types = config::types(&cfg)
            .into_iter()
            .map(|t| {
                // Asked fields first; without `ask` the type's meta data.
                let keys: Vec<String> = if t.ask.is_empty() { t.meta.keys().cloned().collect() } else { t.ask.clone() };
                let fields = keys.iter().map(|k| self.form_field(k, t.meta.get(k).cloned().unwrap_or(serde_json::Value::Null))).collect();
                TypeForm { name: t.name, description: t.description, kind: t.kind, origin: t.origin, dir: t.dir, fields }
            })
            .collect();
        Ok(NewFragmentForm {
            id,
            neighbour,
            types,
            types_dir: self.repo_of(&p.dir).join(config::CONFIG_DIR).join("types"),
            warnings: cfg.warnings.iter().map(|w| self.localize_config(w)).collect(),
        })
    }

    /// Plans a new fragment from the create dialog: with a type (SCH-009) or
    /// as the neighbour, with the name and fields entered (STR-015).
    pub(crate) fn plan_insert_with(
        &self,
        dir: &Path,
        placement: Placement,
        content: &structure::NewContent,
        alias: Option<&str>,
        meta: Option<&std::collections::BTreeMap<String, serde_json::Value>>,
        fragment_type: Option<&Path>,
    ) -> Result<Plan, String> {
        let anchor = self.fragment_at(dir)?;
        match fragment_type {
            Some(t) => {
                let ty = self
                    .fragment_types(dir)
                    .into_iter()
                    .find(|x| x.dir == t)
                    .ok_or_else(|| format!("{}: {}", if self.de() { "Fragmenttyp nicht gefunden" } else { "fragment type not found" }, t.display()))?;
                let empty = std::collections::BTreeMap::new();
                ops::plan_insert_typed(&self.ws, anchor, placement, content, alias, meta.unwrap_or(&empty), &ty)
            }
            None => structure::plan_insert_named(&self.ws, anchor, placement, content, alias, meta),
        }
        .map_err(|e| self.localize_insert(e))
    }

    fn localize_insert(&self, e: String) -> String {
        if self.de() {
            if let Some(rest) = e.strip_prefix("the name '") {
                let name = rest.split('\'').next().unwrap_or("");
                return format!("Der Name '{name}' ist auf dieser Ebene bereits vergeben.");
            }
        }
        self.localize_ops(self.localize(e))
    }

    /// Saves a fragment as a fragment type of the project (`.vdd/types`, SCH-009).
    pub fn plan_save_type(&self, p: &SaveTypeParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        let types = self.repo_of(&p.dir).join(config::CONFIG_DIR).join("types");
        ops::plan_save_type(&self.ws, id, &types, &p.name, &p.description).map_err(|e| {
            if self.de() && e == "the type needs a name" {
                "Der Fragmenttyp braucht einen Namen.".to_string()
            } else {
                self.localize_ops(e)
            }
        })
    }
}
