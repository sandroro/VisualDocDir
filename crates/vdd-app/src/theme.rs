//! Light and dark mode of the standalone app: "system" (the default), "light"
//! or "dark". Every page gets the colours from here. The web editor takes its
//! colours from the `--vscode-*` variables with light fallbacks (editor.css);
//! the dark mode sets these variables, so the editor needs no rules of its own.
//!
//! dd:urn:uuid:2579edfe-4caf-4c24-b5de-62253807e71d?rel=implement

/// Page script: the switch in the page, passed on to all open windows.
pub const THEME_JS: &str = include_str!("theme.js");

/// Colours of the app's own pages, light.
const LIGHT: &str = "--fg: #1f2328; --bg: #ffffff; --muted: #656d76; --accent: #0969da; --btn: #0969da; --border: #d0d7de; --line: #f6f8fa;
  --err: #cf222e; --warn: #9a6700; --ok: #1a7f37;
  --kw: #cf222e; --str: #0a3069; --com: #6e7781; --key: #0550ae; --link: #8250df; --head: #953800; --hint: #6e7781;";

/// The same, dark, and the colours of the web editor.
const DARK: &str = "color-scheme: dark;
  --fg: #e6edf3; --bg: #0d1117; --muted: #8d96a0; --accent: #4493f8; --btn: #1f6feb; --border: #30363d; --line: #161b22;
  --err: #f85149; --warn: #d29922; --ok: #3fb950;
  --kw: #ff7b72; --str: #a5d6ff; --com: #8b949e; --key: #79c0ff; --link: #d2a8ff; --head: #ffa657; --hint: #8b949e;
  --vscode-editor-foreground: #e6edf3; --vscode-editor-background: #0d1117; --vscode-descriptionForeground: #8d96a0;
  --vscode-editorWidget-border: #30363d; --vscode-textLink-foreground: #4493f8; --vscode-textCodeBlock-background: #161b22;
  --vscode-errorForeground: #f85149; --vscode-editorError-foreground: #f85149; --vscode-editorWarning-foreground: #d29922;
  --vscode-editor-findMatchHighlightBackground: #4b3a0a; --vscode-focusBorder: #4493f8;
  --vscode-editorHoverWidget-background: #161b22; --vscode-toolbar-hoverBackground: #262c36; --vscode-sideBar-background: #161b22;
  --vscode-menu-background: #161b22; --vscode-menu-selectionBackground: #1f6feb; --vscode-menu-selectionForeground: #ffffff;
  --vscode-input-background: #0d1117; --vscode-inputOption-activeBackground: rgba(56, 139, 253, 0.3);
  --vscode-button-background: #1f6feb; --vscode-button-foreground: #ffffff;
  --vscode-list-hoverBackground: #262c36; --vscode-list-inactiveSelectionBackground: #182b45;
  --vscode-list-activeSelectionBackground: #1f6feb; --vscode-list-activeSelectionForeground: #ffffff;
  --vscode-notifications-background: #2d333b; --vscode-notifications-foreground: #e6edf3;
  --vscode-badge-background: #1c3557; --vscode-badge-foreground: #e6edf3;
  --vscode-diffEditor-insertedLineBackground: rgba(46, 160, 67, 0.25); --vscode-diffEditor-removedLineBackground: rgba(248, 81, 73, 0.22);
  --vscode-gitDecoration-untrackedResourceForeground: #3fb950; --vscode-gitDecoration-addedResourceForeground: #3fb950;
  --vscode-gitDecoration-modifiedResourceForeground: #d29922; --vscode-gitDecoration-deletedResourceForeground: #f85149;";

/// Rules beyond variables in the dark mode; `ROOT` is the root element.
const DARK_RULES: &str = "
/* Pictures and diagrams are often black on transparent. */
ROOT :is(.vdd-foreign, .vdd-raw-preview, .vdd-preview, .vdd-dialog, #editor) img { background: #fff; }
ROOT .vdd-dialog button.vdd-primary.vdd-danger { background: #da3633; }
";

/// A known mode; anything else (e.g. a typo in the settings) is "system".
pub fn normalize(theme: &str) -> &'static str {
    match theme {
        "light" => "light",
        "dark" => "dark",
        _ => "system",
    }
}

/// Attribute of `<html>`: none lets the system decide.
pub fn root_attribute(theme: &str) -> String {
    match normalize(theme) {
        "system" => String::new(),
        t => format!(" data-theme=\"{t}\""),
    }
}

/// Style of every page. Only on the screen: printed pages are light.
pub fn css() -> String {
    let dark = |root: &str| format!("{root} {{ {DARK} }}{}", DARK_RULES.replace("ROOT", root));
    format!(
        ":root {{ color-scheme: light; {LIGHT} }}\n@media screen and (prefers-color-scheme: dark) {{\n{}}}\n@media screen {{\n{}}}\n{SWITCH}",
        dark(":root:not([data-theme])"),
        dark(":root[data-theme=\"dark\"]")
    )
}

/// Style of the switch: three buttons, the chosen one filled.
const SWITCH: &str = "
.vdd-theme { display: inline-flex; flex: none; border: 1px solid var(--border); border-radius: 6px; overflow: hidden; font: 0.8rem system-ui, 'Segoe UI', sans-serif; white-space: nowrap; }
.vdd-theme button { all: unset; box-sizing: border-box; display: inline-flex; align-items: center; gap: 0.3rem; padding: 0.2rem 0.55rem; color: var(--fg); background: var(--bg); cursor: pointer; }
.vdd-theme button + button { border-left: 1px solid var(--border); }
.vdd-theme button:hover { background: var(--line); }
.vdd-theme button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.vdd-theme button[aria-pressed=true] { background: var(--btn); color: #fff; }
.vdd-theme svg { width: 1em; height: 1em; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
.vdd-theme-corner { float: right; margin: 0 0 0.5rem 1rem; }
/* Bars beside docked panels (EDT-024) are narrower than the window: only the symbols. */
.vdd-app-bar, .src-bar { container-type: inline-size; }
@container (max-width: 44rem) { .vdd-theme span { display: none; } }
@media print { .vdd-theme { display: none; } }
";

/// The switch "Light / Dark / System" of a page; theme.js makes it work.
pub fn switch(theme: &str, de: bool) -> String {
    const SUN: &str = "<circle cx=\"8\" cy=\"8\" r=\"3\"/><path d=\"M8 1v1.5M8 13.5V15M1 8h1.5M13.5 8H15M3 3l1 1M12 12l1 1M3 13l1-1M12 4l1-1\"/>";
    const MOON: &str = "<path d=\"M13.5 9.5A6 6 0 0 1 6.5 2.5a6 6 0 1 0 7 7z\"/>";
    const SCREEN: &str = "<rect x=\"1.5\" y=\"2.5\" width=\"13\" height=\"8.5\" rx=\"1\"/><path d=\"M5.5 14h5M8 11v3\"/>";
    let now = normalize(theme);
    let (label, names) = if de {
        ("Darstellung", [("Hell", "Heller Modus"), ("Dunkel", "Dunkler Modus"), ("System", "Wie das Betriebssystem")])
    } else {
        ("Appearance", [("Light", "Light mode"), ("Dark", "Dark mode"), ("System", "As the operating system")])
    };
    let buttons: String = [("light", SUN), ("dark", MOON), ("system", SCREEN)]
        .iter()
        .zip(names)
        .map(|((mode, icon), (name, title))| {
            format!("<button type=\"button\" data-mode=\"{mode}\" aria-pressed=\"{}\" aria-label=\"{title}\" title=\"{title}\"><svg viewBox=\"0 0 16 16\" aria-hidden=\"true\">{icon}</svg><span>{name}</span></button>", *mode == now)
        })
        .collect();
    format!("<div class=\"vdd-theme\" role=\"group\" aria-label=\"{label}\">{buttons}</div>")
}

/// The switch in the upper right corner of a page without a bar.
pub fn corner(theme: &str, de: bool) -> String {
    format!("<div class=\"vdd-theme-corner\">{}</div>", switch(theme, de))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new colour in editor.css with a light fallback needs a dark value here.
    #[test]
    fn dark_mode_covers_the_colours_of_the_editor() {
        let css = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../editors/web/src/editor.css")).unwrap();
        let mut missing = Vec::new();
        for part in css.split("var(--vscode-").skip(1) {
            let Some((name, rest)) = part.split_once(',') else { continue };
            // Fonts, fallbacks to variables that are dark already, and none at all.
            let fallback = rest.trim_start();
            if name.ends_with("font-family") || ["var(", "inherit", "transparent"].iter().any(|f| fallback.starts_with(f)) {
                continue;
            }
            if !DARK.contains(&format!("--vscode-{name}:")) {
                missing.push(name.to_string());
            }
        }
        assert!(missing.is_empty(), "no dark value in theme.rs: {missing:?}");
    }

    #[test]
    fn unknown_modes_follow_the_system() {
        assert_eq!(root_attribute(""), "");
        assert_eq!(root_attribute("\"><script>"), "");
        assert_eq!(root_attribute("dark"), " data-theme=\"dark\"");
        assert!(switch("dunkel", true).contains("data-mode=\"system\" aria-pressed=\"true\""));
    }
}
