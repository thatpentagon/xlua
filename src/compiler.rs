//! Compilation orchestration: resolves imports, drives the transpiler, and
//! supports multi-threaded compilation of many files at once.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::parser::ParseError;

/// Options controlling compilation behaviour.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    /// Whether to inline imported modules instead of emitting `require`.
    pub inline_imports: bool,
    /// Directory used to resolve `import name` statements.
    pub search_dirs: Vec<PathBuf>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        CompileOptions {
            inline_imports: false,
            search_dirs: vec![PathBuf::from(".")],
        }
    }
}

#[derive(Debug)]
pub enum CompileError {
    Io(std::io::Error),
    Parse(ParseError),
    MissingImport { name: String },
}

impl From<std::io::Error> for CompileError {
    fn from(e: std::io::Error) -> Self {
        CompileError::Io(e)
    }
}

impl From<ParseError> for CompileError {
    fn from(e: ParseError) -> Self {
        CompileError::Parse(e)
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::Io(e) => write!(f, "io error: {e}"),
            CompileError::Parse(e) => {
                write!(f, "parse error at line {}: {}", e.span.line, e.message)
            }
            CompileError::MissingImport { name } => write!(f, "could not resolve import `{name}`"),
        }
    }
}

/// Compile a single Xlua source string to Luau.
pub fn compile_source(src: &str, options: &CompileOptions) -> Result<String, CompileError> {
    let program = crate::parser::parse(src)?;

    // Resolve imports.
    let mut preamble = String::new();
    for import in &program.imports {
        if options.inline_imports {
            let path = resolve_import(&import.name, &options.search_dirs)?;
            let imported_src = std::fs::read_to_string(&path)?;
            let imported = compile_source(&imported_src, options)?;
            preamble.push_str(&imported);
            preamble.push('\n');
        } else {
            preamble.push_str(&format!(
                "local {} = require(\"{}\")\n",
                import.name, import.name
            ));
        }
    }

    let body = crate::codegen::Codegen::new().generate(&program);
    Ok(format!("{preamble}{body}"))
}

/// Resolve an `import name` to a source file on disk.
fn resolve_import(name: &str, dirs: &[PathBuf]) -> Result<PathBuf, CompileError> {
    for dir in dirs {
        let mut candidates = vec![
            dir.join(format!("{name}.xl")),
            dir.join(name).join("init.xl"),
            dir.join(name).join("mod.xl"),
        ];
        candidates.push(dir.join(name).with_extension("xlua"));
        for c in candidates {
            if c.is_file() {
                return Ok(c);
            }
        }
    }
    Err(CompileError::MissingImport {
        name: name.to_string(),
    })
}

/// Compile a file on disk, returning the Luau output.
pub fn compile_file(path: &Path, options: &CompileOptions) -> Result<String, CompileError> {
    let src = std::fs::read_to_string(path)?;
    let mut dirs = options.search_dirs.clone();
    if let Some(parent) = path.parent() {
        dirs.push(parent.to_path_buf());
    }
    let opts = CompileOptions {
        search_dirs: dirs,
        ..options.clone()
    };
    compile_source(&src, &opts)
}

/// Compile many files in parallel using a thread pool.
///
/// Returns a vector of `(input_path, luau_output, error)` so a single bad
/// file does not abort the whole build.
pub fn compile_many(
    paths: &[PathBuf],
    options: &CompileOptions,
) -> Vec<(PathBuf, Result<String, CompileError>)> {
    paths
        .par_iter()
        .map(|p| (p.clone(), compile_file(p, options)))
        .collect()
}

/// Recursively discover Xlua source files under a directory, skipping
/// hidden directories and common build output folders.
pub fn discover_sources(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    walk(root, &mut out, &mut seen);
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if seen.insert(path.clone()) {
                walk(&path, out, seen);
            }
        } else if let Some(ext) = path.extension() {
            if ext == crate::FILE_EXTENSION {
                out.push(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_basic_source() {
        let opts = CompileOptions::default();
        let out = compile_source("func main() {\n    return 42\n}\n", &opts).unwrap();
        assert!(out.contains("local function main()"));
    }

    #[test]
    fn import_emits_require() {
        let opts = CompileOptions::default();
        let out = compile_source("import utils\n", &opts).unwrap();
        assert!(out.contains("local utils = require(\"utils\")"));
    }
}
