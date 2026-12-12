//! Embedded Roblox API dataset for IntelliSense.
//!
//! The dataset is generated from Roblox's official API dump by
//! `tools/gen_roblox_api.py` and embedded at compile time. It contains every
//! class, property, function, event, callback and enum in the Roblox engine,
//! so the language server can offer accurate completions and hover docs.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    Property,
    Function,
    Event,
    Callback,
}

impl MemberKind {
    fn from_str(s: &str) -> Self {
        match s {
            "Function" => MemberKind::Function,
            "Event" => MemberKind::Event,
            "Callback" => MemberKind::Callback,
            _ => MemberKind::Property,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MemberInfo {
    pub kind: MemberKind,
    /// Property type, or None for functions.
    pub ty: Option<String>,
    /// Function/event return type.
    pub ret: Option<String>,
    pub params: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct ClassInfo {
    pub superclass: Option<String>,
    pub members: HashMap<String, MemberInfo>,
}

#[derive(Debug, Default)]
pub struct RobloxApi {
    classes: HashMap<String, ClassInfo>,
    enums: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct RawApi {
    #[serde(default)]
    classes: HashMap<String, RawClass>,
    #[serde(default)]
    enums: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct RawClass {
    #[serde(rename = "super", default)]
    superclass: Option<String>,
    #[serde(default)]
    members: HashMap<String, RawMember>,
}

#[derive(Deserialize)]
struct RawMember {
    kind: String,
    #[serde(rename = "type", default)]
    ty: Option<String>,
    #[serde(default)]
    ret: Option<String>,
    #[serde(default)]
    params: Vec<RawParam>,
}

#[derive(Deserialize)]
struct RawParam {
    name: String,
    #[serde(rename = "type", default)]
    ty: String,
}

const API_JSON: &str = include_str!("data/roblox_api.json");

/// Well-known global names and the class type they resolve to.
const GLOBALS: &[(&str, &str)] = &[
    ("game", "DataModel"),
    ("workspace", "Workspace"),
    ("script", "Script"),
    ("plugin", "Plugin"),
];

/// The global Lua/`Roblox` standard library functions and libraries.
pub const GLOBAL_FUNCTIONS: &[&str] = &[
    "print",
    "warn",
    "error",
    "assert",
    "typeof",
    "type",
    "tostring",
    "tonumber",
    "require",
    "wait",
    "spawn",
    "delay",
    "tick",
    "time",
    "elapsedTime",
];

pub const GLOBAL_LIBRARIES: &[&str] = &[
    "string",
    "table",
    "math",
    "os",
    "task",
    "coroutine",
    "utf8",
    "bit32",
    "debug",
    "buffer",
    "vector",
    "Instance",
    "Enum",
];

impl RobloxApi {
    /// Load the embedded dataset (parsed once, then cached).
    pub fn global() -> &'static RobloxApi {
        static API: OnceLock<RobloxApi> = OnceLock::new();
        API.get_or_init(|| {
            let raw: RawApi =
                serde_json::from_str(API_JSON).expect("embedded Roblox API dataset is valid JSON");
            let mut classes = HashMap::with_capacity(raw.classes.len());
            for (name, rc) in raw.classes {
                let mut members = HashMap::with_capacity(rc.members.len());
                for (mname, rm) in rc.members {
                    members.insert(
                        mname,
                        MemberInfo {
                            kind: MemberKind::from_str(&rm.kind),
                            ty: rm.ty,
                            ret: rm.ret,
                            params: rm.params.into_iter().map(|p| (p.name, p.ty)).collect(),
                        },
                    );
                }
                classes.insert(
                    name,
                    ClassInfo {
                        superclass: rc.superclass,
                        members,
                    },
                );
            }
            Self::augment(&mut classes);
            RobloxApi {
                classes,
                enums: raw.enums,
            }
        })
    }

    /// Add well-known static/constructor members the API dump omits
    /// (e.g. `Instance.new`).
    fn augment(classes: &mut HashMap<String, ClassInfo>) {
        if let Some(inst) = classes.get_mut("Instance") {
            inst.members.insert(
                "new".to_string(),
                MemberInfo {
                    kind: MemberKind::Function,
                    ty: None,
                    ret: Some("Instance".to_string()),
                    params: vec![("className".to_string(), "string".to_string())],
                },
            );
            inst.members.insert(
                "fromExisting".to_string(),
                MemberInfo {
                    kind: MemberKind::Function,
                    ty: None,
                    ret: Some("Instance".to_string()),
                    params: vec![("instance".to_string(), "Instance".to_string())],
                },
            );
        }
    }
}

impl RobloxApi {
    pub fn class(&self, name: &str) -> Option<&ClassInfo> {
        self.classes.get(name)
    }

    pub fn is_class(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }

    /// Resolve a member name on a class, walking the superclass chain.
    pub fn member(&self, class: &str, member: &str) -> Option<&MemberInfo> {
        let mut cur = Some(class);
        while let Some(c) = cur {
            let info = self.classes.get(c)?;
            if let Some(m) = info.members.get(member) {
                return Some(m);
            }
            cur = info.superclass.as_deref();
        }
        None
    }

    /// All member names available on a class (including inherited ones).
    pub fn member_names(&self, class: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut cur = Some(class);
        while let Some(c) = cur {
            if let Some(info) = self.classes.get(c) {
                for name in info.members.keys() {
                    if seen.insert(name.clone()) {
                        out.push(name.clone());
                    }
                }
                cur = info.superclass.as_deref();
            } else {
                break;
            }
        }
        out.sort();
        out
    }

    pub fn enum_items(&self, name: &str) -> Option<&[String]> {
        self.enums.get(name).map(|v| v.as_slice())
    }

    pub fn is_enum(&self, name: &str) -> bool {
        self.enums.contains_key(name)
    }

    pub fn class_names(&self) -> impl Iterator<Item = &String> {
        self.classes.keys()
    }

    pub fn enum_names(&self) -> impl Iterator<Item = &String> {
        self.enums.keys()
    }

    /// Resolve a global name to a class type, if any.
    pub fn global_class(&self, name: &str) -> Option<String> {
        if let Some((_, cls)) = GLOBALS.iter().find(|(n, _)| *n == name) {
            return Some((*cls).to_string());
        }
        // Class names are globals in Luau (e.g. `Instance.new`).
        if self.classes.contains_key(name) {
            return Some(name.to_string());
        }
        None
    }

    /// Format a member as a human-readable signature for hover/completion.
    pub fn describe_member(&self, member: &MemberInfo, name: &str) -> String {
        match member.kind {
            MemberKind::Property => format!("{}: {}", name, member.ty.as_deref().unwrap_or("any")),
            MemberKind::Function => {
                let params: Vec<String> = member
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {t}"))
                    .collect();
                let ret = member.ret.as_deref().unwrap_or("void");
                format!("{name}({}) -> {}", params.join(", "), ret)
            }
            MemberKind::Event => {
                let params: Vec<String> = member
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {t}"))
                    .collect();
                format!("event {name}({})", params.join(", "))
            }
            MemberKind::Callback => format!("callback {name}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_full_api() {
        let api = RobloxApi::global();
        assert!(api.is_class("Instance"));
        assert!(api.is_class("Part"));
        assert!(api.is_class("Players"));
        assert!(api.is_enum("Material"));
        assert!(api.enum_items("Material").is_some());
    }

    #[test]
    fn resolves_instance_members() {
        let api = RobloxApi::global();
        let name = api.member("Instance", "Name").expect("Name property");
        assert_eq!(name.kind, MemberKind::Property);
        assert_eq!(name.ty.as_deref(), Some("string"));

        // Inheritance: Part -> BasePart -> PVInstance -> Instance.
        let names = api.member_names("Part");
        assert!(names.iter().any(|n| n == "Name"));
        assert!(names.iter().any(|n| n == "Position"));
    }

    #[test]
    fn instance_new_is_augmented() {
        let api = RobloxApi::global();
        let new = api.member("Instance", "new").expect("Instance.new");
        assert_eq!(new.kind, MemberKind::Function);
        assert_eq!(new.ret.as_deref(), Some("Instance"));
    }
}
