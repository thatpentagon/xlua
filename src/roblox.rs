//! Roblox Studio project integration.
//!
//! Supports reading Rojo project files (`default.project.json`), discovering
//! the source folders they map, and producing Roblox script artifacts (XML
//! for `.rbxmx`/`.rbxlx` place/model files) from transpiled Luau.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A parsed Rojo `default.project.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RbxProject {
    pub name: String,
    #[serde(default)]
    pub tree: BTreeMap<String, RbxNode>,
}

/// A single entry in a Rojo project tree.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(untagged)]
pub enum RbxNode {
    /// A folder mapping a filesystem path into the DataModel.
    #[serde(rename_all = "camelCase")]
    Folder {
        #[serde(rename = "$path")]
        path: Option<String>,
        #[serde(default)]
        #[serde(flatten)]
        children: BTreeMap<String, RbxNode>,
    },
    #[default]
    Empty,
}

impl RbxProject {
    /// Read a Rojo project file from disk.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    /// Recursively collect every `$path` source directory in the tree.
    pub fn source_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        collect_dirs(&self.tree, &mut dirs);
        dirs
    }
}

fn collect_dirs(tree: &BTreeMap<String, RbxNode>, out: &mut Vec<PathBuf>) {
    for node in tree.values() {
        if let RbxNode::Folder { path, children } = node {
            if let Some(p) = path {
                out.push(PathBuf::from(p));
            }
            collect_dirs(children, out);
        }
    }
}

/// Build a Rojo project file mapping a `.xl` source directory into a
/// directory of transpiled `.luau` files, one per script.
pub fn generate_project(name: &str, source_dir: &str, build_dir: &str) -> RbxProject {
    let mut tree = BTreeMap::new();

    let mut shared = BTreeMap::new();
    shared.insert(
        "Xlua".to_string(),
        RbxNode::Folder {
            path: Some(source_dir.to_string()),
            children: BTreeMap::new(),
        },
    );
    tree.insert(
        "ReplicatedStorage".to_string(),
        RbxNode::Folder {
            path: Some(build_dir.to_string()),
            children: shared,
        },
    );

    RbxProject {
        name: name.to_string(),
        tree,
    }
}

/// Wrap Luau source in a Roblox `ModuleScript` XML fragment, suitable for
/// embedding in `.rbxmx` / `.rbxlx` files.
pub fn module_script_xml(source: &str) -> String {
    let escaped = xml_escape(source);
    format!(
        "<Item class=\"ModuleScript\">\n  <Properties>\n    <string name=\"Name\">ModuleScript</string>\n  </Properties>\n  <ProtectedString name=\"Source\">{}</ProtectedString>\n</Item>",
        escaped
    )
}

/// Wrap Luau source in a Roblox `Script` XML fragment.
pub fn script_xml(source: &str) -> String {
    let escaped = xml_escape(source);
    format!(
        "<Item class=\"Script\">\n  <Properties>\n    <string name=\"Name\">Script</string>\n  </Properties>\n  <ProtectedString name=\"Source\">{}</ProtectedString>\n</Item>",
        escaped
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_dirs_are_collected() {
        let p = generate_project("test", "src", "build");
        let dirs = p.source_dirs();
        assert!(dirs.iter().any(|d| d.to_string_lossy() == "src"));
        assert!(dirs.iter().any(|d| d.to_string_lossy() == "build"));
    }

    #[test]
    fn module_script_xml_escapes() {
        let xml = module_script_xml("local x = 1 < 2");
        assert!(xml.contains("&lt;"));
        assert!(xml.contains("ModuleScript"));
    }
}
