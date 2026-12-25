//! Object formats of DocDir (`object.*`): the one list everything else
//! derives from – loading, names, insert menu, conversion of code blocks and
//! images (STR-018), export, file dialogs, the web editor (NFR-010).
//!
//! **A new format of DocDir is one entry here.** `tests/objects.rs` compares
//! the list with DocDir's `default.do` and refuses format names elsewhere.
//!
//! dd:urn:uuid:c01a8a19-c23e-4f34-a1a0-9a7496544c4f?rel=implement
//! dd:urn:uuid:534d5419-3ad5-4b47-9579-eee64c7579b3?rel=implement

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectClass {
    /// Finished picture, used as it is.
    Image,
    /// Text DocDir draws; edited as source.
    Diagram,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectType {
    /// Extension DocDir reads: `object.<ext>`.
    pub ext: &'static str,
    /// Name shown to users.
    pub name: &'static str,
    pub class: ObjectClass,
    /// Extensions of files the user picks, stored as `object.<ext>`.
    pub files: &'static [&'static str],
    /// Languages of Markdown code blocks with this content.
    pub languages: &'static [&'static str],
    pub mime: &'static str,
    /// Content of a new diagram.
    pub template: &'static str,
    /// First DocDir that draws it (CHK-005); none: every supported one.
    pub since: Option<&'static str>,
    /// Lines around a source that lacks them.
    #[serde(skip)]
    pub envelope: Option<Envelope>,
}

/// DocDir hands the object file to the tool as it is; code blocks often leave
/// out the lines the tool needs around the source.
#[derive(Debug)]
pub struct Envelope {
    /// Start of the line that shows that the lines are there.
    pub marker: &'static str,
    pub start: &'static str,
    pub end: &'static str,
}

const TEXT: &str = "text/plain; charset=utf-8";

/// All object formats, in DocDir's order of precedence (`default.do`).
pub const OBJECT_TYPES: &[ObjectType] = &[
    ObjectType {
        ext: "plantuml",
        name: "PlantUML",
        class: ObjectClass::Diagram,
        files: &["plantuml"],
        languages: &["plantuml", "puml"],
        mime: TEXT,
        template: "@startuml\nAlice -> Bob: Anfrage\nBob --> Alice: Antwort\n@enduml\n",
        since: None,
        envelope: Some(Envelope { marker: "@start", start: "@startuml", end: "@enduml" }),
    },
    ObjectType {
        ext: "ditaa",
        name: "ditaa",
        class: ObjectClass::Diagram,
        files: &["ditaa"],
        languages: &["ditaa"],
        mime: TEXT,
        template: "+--------+     +--------+\n| Quelle |---->|  Ziel  |\n+--------+     +--------+\n",
        since: None,
        envelope: None,
    },
    ObjectType {
        ext: "dot",
        name: "Graphviz",
        class: ObjectClass::Diagram,
        files: &["dot"],
        languages: &["dot", "graphviz"],
        mime: TEXT,
        template: "digraph G {\n  A -> B;\n  B -> C;\n}\n",
        since: None,
        envelope: None,
    },
    ObjectType {
        ext: "pikchr",
        name: "Pikchr",
        class: ObjectClass::Diagram,
        files: &["pikchr"],
        languages: &["pikchr"],
        mime: TEXT,
        template: "box \"Quelle\"\narrow\nbox \"Ziel\"\n",
        since: None,
        envelope: None,
    },
    ObjectType {
        ext: "mermaid",
        name: "Mermaid",
        class: ObjectClass::Diagram,
        files: &["mermaid", "mmd"],
        languages: &["mermaid"],
        mime: TEXT,
        template: "flowchart LR\n  A[Quelle] --> B[Ziel]\n",
        since: Some("1.2.0"),
        envelope: None,
    },
    image("svg", "SVG", &["svg"], "image/svg+xml"),
    image("jpeg", "JPEG", &["jpeg", "jpg"], "image/jpeg"),
    image("png", "PNG", &["png"], "image/png"),
    image("pdf", "PDF", &["pdf"], "application/pdf"),
];

const fn image(ext: &'static str, name: &'static str, files: &'static [&'static str], mime: &'static str) -> ObjectType {
    ObjectType { ext, name, class: ObjectClass::Image, files, languages: &[], mime, template: "", since: None, envelope: None }
}

/// Format of a file extension (`jpg`, `PNG`), if DocDir knows it.
pub fn by_file(ext: &str) -> Option<&'static ObjectType> {
    OBJECT_TYPES.iter().find(|o| o.files.iter().any(|f| f.eq_ignore_ascii_case(ext)))
}

/// Diagram format of a code block language (`dot`, `graphviz`).
pub fn by_language(language: &str) -> Option<&'static ObjectType> {
    OBJECT_TYPES.iter().find(|o| o.languages.iter().any(|l| l.eq_ignore_ascii_case(language)))
}

/// Whether `object.<ext>` is the source of a diagram.
pub fn is_diagram(ext: &str) -> bool {
    OBJECT_TYPES.iter().any(|o| o.ext == ext && o.class == ObjectClass::Diagram)
}

/// Names of all formats, for messages.
pub fn names() -> String {
    OBJECT_TYPES.iter().map(|o| o.name).collect::<Vec<_>>().join(", ")
}
