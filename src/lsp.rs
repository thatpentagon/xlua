//! Language server (LSP) for Xlua.
//!
//! Provides:
//! - Roblox API IntelliSense (real classes, members, enums from the official
//!   API dump), including `rblx.game.Players.LocalPlayer...` chains
//! - Syntax diagnostics with source positions
//! - Import completion and go-to-definition
//! - Multi-file support (cross-file symbol completion and definitions)

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tower_lsp::jsonrpc::Result as LspResult;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

use crate::ast::{FunctionDef, Program};
use crate::parser::ParseError;
use crate::roblox_api::{MemberKind, RobloxApi};

// ---------------------------------------------------------------------------
// Workspace indexing
// ---------------------------------------------------------------------------

/// Symbols exported from a single Xlua file.
#[derive(Debug, Default)]
struct FileSymbols {
    functions: HashMap<String, FunctionDef>,
    structs: HashSet<String>,
    lets: HashSet<String>,
    imports: Vec<String>,
}

#[derive(Debug)]
struct Backend {
    client: Client,
    documents: Mutex<HashMap<Url, String>>,
    index: Mutex<HashMap<Url, FileSymbols>>,
}

fn parse_program(src: &str) -> Result<Program, ParseError> {
    crate::parser::parse(src)
}

fn index_symbols(program: &Program) -> FileSymbols {
    let mut sym = FileSymbols::default();
    for f in &program.functions {
        sym.functions.insert(f.name.clone(), f.clone());
    }
    for s in &program.structs {
        sym.structs.insert(s.name.clone());
    }
    for stmt in &program.statements {
        if let crate::ast::Stmt::Let { name, .. } = stmt {
            sym.lets.insert(name.clone());
        }
    }
    for imp in &program.imports {
        sym.imports.push(imp.name.clone());
    }
    sym
}

impl Backend {
    fn document_text(&self, uri: &Url) -> Option<String> {
        self.documents.lock().unwrap().get(uri).cloned()
    }

    fn reindex(&self, uri: &Url, text: &str) {
        let symbols = parse_program(text)
            .map(|p| index_symbols(&p))
            .unwrap_or_default();
        self.index.lock().unwrap().insert(uri.clone(), symbols);
    }

    async fn publish_diagnostics(&self, uri: Url, text: &str) {
        let diagnostics = match parse_program(text) {
            Ok(_) => Vec::new(),
            Err(e) => vec![self.parse_error_diagnostic(&e)],
        };
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
    }

    fn parse_error_diagnostic(&self, e: &ParseError) -> Diagnostic {
        let line = (e.span.line as u32).saturating_sub(1);
        let col = e.span.col as u32;
        Diagnostic {
            range: Range {
                start: Position {
                    line,
                    character: col,
                },
                end: Position {
                    line,
                    character: col + 1,
                },
            },
            severity: Some(DiagnosticSeverity::ERROR),
            message: e.message.clone(),
            source: Some("xlua".to_string()),
            ..Default::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Roblox API path resolution
// ---------------------------------------------------------------------------

/// Resolve a dotted `rblx.` path to a Roblox class type, walking member types.
/// Returns `None` when the path can't be resolved.
fn resolve_rblx_type(api: &RobloxApi, parts: &[&str]) -> Option<String> {
    let mut current: Option<String> = None;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            current = api.global_class(part);
            if current.is_none() && api.is_enum(part) {
                return Some(format!("Enum:{}", part));
            }
        } else {
            let ty = current.as_ref()?;
            // `Instance.new("ClassName")` resolves to that class.
            if ty == "Instance" {
                if let Some(cls) = extract_new_arg(part) {
                    if api.is_class(cls) {
                        current = Some(cls.to_string());
                        continue;
                    }
                }
            }
            let member = api.member(ty, part);
            let resolved = match member {
                Some(m) => match m.kind {
                    MemberKind::Property => m.ty.clone(),
                    MemberKind::Function | MemberKind::Event | MemberKind::Callback => {
                        m.ret.clone()
                    }
                },
                // `game.Players` — services are classes not always declared
                // as DataModel properties, so fall back to the class name.
                None if api.is_class(part) => Some(part.to_string()),
                None => None,
            };
            current = resolved;
        }
    }
    current
}

/// Extract the class name from an `Instance.new("ClassName")` argument.
fn extract_new_arg(part: &str) -> Option<&str> {
    let rest = part.strip_prefix("new(")?;
    let rest = rest.strip_suffix(')')?;
    let name = rest.trim_matches('"').trim_matches('\'');
    (!name.is_empty()).then_some(name)
}

/// Extract the `rblx.` dotted path immediately before the cursor.
/// Returns `(path_parts, trailing_dot)`.
fn rblx_path_before(prefix: &str) -> Option<(Vec<String>, bool)> {
    let idx = prefix.rfind("rblx.")?;
    let after = &prefix[idx + "rblx.".len()..];
    let trailing_dot = after.ends_with('.');
    let parts: Vec<String> = after
        .trim_end_matches('.')
        .split('.')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    Some((parts, trailing_dot))
}

/// The identifier currently being typed at the cursor (the last word).
fn current_word(prefix: &str) -> String {
    prefix
        .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .next()
        .unwrap_or("")
        .to_string()
}

// ---------------------------------------------------------------------------
// Completion
// ---------------------------------------------------------------------------

fn member_completion(
    api: &RobloxApi,
    class: &str,
    insert_text: impl Fn(&str) -> String,
) -> Vec<CompletionItem> {
    api.member_names(class)
        .into_iter()
        .map(|name| {
            let member = api.member(class, &name);
            let kind = match member.map(|m| m.kind) {
                Some(MemberKind::Property) => CompletionItemKind::FIELD,
                Some(MemberKind::Function) => CompletionItemKind::METHOD,
                Some(MemberKind::Event) | Some(MemberKind::Callback) => CompletionItemKind::EVENT,
                None => CompletionItemKind::FIELD,
            };
            let detail = member.map(|m| api.describe_member(m, &name));
            CompletionItem {
                label: name.clone(),
                kind: Some(kind),
                detail,
                insert_text: Some(insert_text(&name)),
                ..Default::default()
            }
        })
        .collect()
}

/// Completion for global `rblx.` scope: classes, globals, libraries, enums.
fn global_completion(api: &RobloxApi) -> Vec<CompletionItem> {
    let mut items: Vec<CompletionItem> = api
        .class_names()
        .map(|n| CompletionItem {
            label: n.clone(),
            kind: Some(CompletionItemKind::CLASS),
            insert_text: Some(format!("{n}.")),
            ..Default::default()
        })
        .collect();

    items.extend(
        crate::roblox_api::GLOBAL_FUNCTIONS
            .iter()
            .map(|n| CompletionItem {
                label: n.to_string(),
                kind: Some(CompletionItemKind::FUNCTION),
                ..Default::default()
            }),
    );
    items.extend(
        crate::roblox_api::GLOBAL_LIBRARIES
            .iter()
            .map(|n| CompletionItem {
                label: n.to_string(),
                kind: Some(CompletionItemKind::MODULE),
                insert_text: Some(format!("{n}.")),
                ..Default::default()
            }),
    );
    items.extend(api.enum_names().map(|n| CompletionItem {
        label: format!("Enum.{n}"),
        kind: Some(CompletionItemKind::ENUM),
        insert_text: Some(format!("Enum.{n}.")),
        ..Default::default()
    }));
    items
}

fn enum_completion(api: &RobloxApi, enum_name: &str) -> Vec<CompletionItem> {
    api.enum_items(enum_name)
        .map(|items| {
            items
                .iter()
                .map(|item| CompletionItem {
                    label: item.clone(),
                    kind: Some(CompletionItemKind::ENUM_MEMBER),
                    ..Default::default()
                })
                .collect()
        })
        .unwrap_or_default()
}

fn keyword_completions() -> Vec<CompletionItem> {
    let keywords = [
        ("func", "Define a function", CompletionItemKind::KEYWORD),
        (
            "struct",
            "Define a struct / type",
            CompletionItemKind::KEYWORD,
        ),
        (
            "import",
            "Import another module",
            CompletionItemKind::KEYWORD,
        ),
        ("let", "Declare a variable", CompletionItemKind::KEYWORD),
        ("const", "Declare a constant", CompletionItemKind::KEYWORD),
        ("if", "Conditional branch", CompletionItemKind::KEYWORD),
        ("else", "Alternative branch", CompletionItemKind::KEYWORD),
        ("while", "While loop", CompletionItemKind::KEYWORD),
        ("for", "For loop", CompletionItemKind::KEYWORD),
        ("return", "Return a value", CompletionItemKind::KEYWORD),
    ];
    keywords
        .iter()
        .map(|(label, detail, kind)| CompletionItem {
            label: label.to_string(),
            kind: Some(*kind),
            detail: Some(detail.to_string()),
            insert_text: Some(label.to_string()),
            ..Default::default()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// LanguageServer impl
// ---------------------------------------------------------------------------

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> LspResult<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![
                        ".".to_string(),
                        ":".to_string(),
                        "r".to_string(),
                        ">".to_string(),
                        " ".to_string(),
                    ]),
                    ..Default::default()
                }),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                signature_help_provider: Some(SignatureHelpOptions {
                    trigger_characters: Some(vec!["(".to_string(), ",".to_string()]),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "xlua language server ready")
            .await;
    }

    async fn shutdown(&self) -> LspResult<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let text = params.text_document.text.clone();
        self.documents
            .lock()
            .unwrap()
            .insert(uri.clone(), text.clone());
        self.reindex(&uri, &text);
        self.publish_diagnostics(uri, &text).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let Some(text) = params.content_changes.into_iter().last().map(|c| c.text) else {
            return;
        };
        self.documents
            .lock()
            .unwrap()
            .insert(uri.clone(), text.clone());
        self.reindex(&uri, &text);
        self.publish_diagnostics(uri, &text).await;
    }

    async fn completion(&self, params: CompletionParams) -> LspResult<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let pos = params.text_document_position.position;
        let Some(text) = self.document_text(&uri) else {
            return Ok(None);
        };

        let Some(line) = text.lines().nth(pos.line as usize) else {
            return Ok(None);
        };
        let prefix: String = line.chars().take(pos.character as usize).collect();
        let api = RobloxApi::global();

        // Import completion: `import <partial>`
        if let Some(idx) = prefix.rfind("import") {
            let after = &prefix[idx + "import".len()..];
            let has_space = after.trim_start().is_empty() || !after.trim_start().contains('.');
            if has_space && !after.contains('(') {
                let word = current_word(after);
                let mut items = self.module_completions(&uri, &word).await;
                items.extend(self.cross_file_symbol_completions(&word));
                return Ok(Some(CompletionResponse::Array(items)));
            }
        }

        // Roblox API completion: `rblx.` / `rblx->`
        if let Some((parts, trailing_dot)) = rblx_path_before(&prefix) {
            let items = if parts.is_empty() {
                global_completion(api)
            } else if trailing_dot {
                // Complete members of the resolved type.
                match resolve_rblx_type(api, &parts.iter().map(|s| s.as_str()).collect::<Vec<_>>())
                {
                    Some(ty) if ty.starts_with("Enum:") => {
                        enum_completion(api, ty.strip_prefix("Enum:").unwrap_or_default())
                    }
                    Some(ty) => member_completion(api, &ty, |n| n.to_string()),
                    None => Vec::new(),
                }
            } else {
                // Mid-word: complete the current segment against members.
                let last = parts.last().map(|s| s.as_str()).unwrap_or("");
                let parent: Vec<&str> = parts[..parts.len().saturating_sub(1)]
                    .iter()
                    .map(|s| s.as_str())
                    .collect();
                if parent.is_empty() {
                    global_completion(api)
                        .into_iter()
                        .filter(|c| c.label.starts_with(last))
                        .collect()
                } else if let Some(ty) = resolve_rblx_type(api, &parent) {
                    if ty.starts_with("Enum:") {
                        enum_completion(api, ty.strip_prefix("Enum:").unwrap_or_default())
                            .into_iter()
                            .filter(|c| c.label.starts_with(last))
                            .collect()
                    } else {
                        member_completion(api, &ty, |n| n.to_string())
                            .into_iter()
                            .filter(|c| c.label.starts_with(last))
                            .collect()
                    }
                } else {
                    Vec::new()
                }
            };

            return Ok(Some(CompletionResponse::Array(items)));
        }

        // Fall back to keywords.
        Ok(Some(CompletionResponse::Array(keyword_completions())))
    }

    async fn hover(&self, params: HoverParams) -> LspResult<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let Some(text) = self.document_text(&uri) else {
            return Ok(None);
        };
        let Some(line) = text.lines().nth(pos.line as usize) else {
            return Ok(None);
        };
        let prefix: String = line.chars().take(pos.character as usize).collect();

        if let Some((parts, _)) = rblx_path_before(&prefix) {
            if parts.len() >= 2 {
                let api = RobloxApi::global();
                let parent: Vec<&str> = parts[..parts.len() - 1]
                    .iter()
                    .map(|s| s.as_str())
                    .collect();
                let member = parts.last().unwrap();
                if let Some(ty) = resolve_rblx_type(api, &parent) {
                    if let Some(m) = api.member(&ty, member) {
                        let doc = api.describe_member(m, member);
                        return Ok(Some(Hover {
                            contents: HoverContents::Markup(MarkupContent {
                                kind: MarkupKind::Markdown,
                                value: format!("```luau\n{}\n```", doc),
                            }),
                            range: None,
                        }));
                    }
                }
            }
        }

        Ok(None)
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> LspResult<Option<GotoDefinitionResponse>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let Some(text) = self.document_text(&uri) else {
            return Ok(None);
        };
        let Some(line) = text.lines().nth(pos.line as usize) else {
            return Ok(None);
        };
        let prefix: String = line.chars().take(pos.character as usize).collect();

        // `import name` -> go to the imported file.
        if let Some(idx) = prefix.rfind("import") {
            let after = prefix[idx + "import".len()..].trim();
            let name = after
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '/'))
                .next()
                .unwrap_or("");
            if !name.is_empty() {
                if let Some(path) = self.resolve_module_path(&uri, name) {
                    let target = Url::from_file_path(path).ok();
                    return Ok(target.map(|u| {
                        GotoDefinitionResponse::Scalar(Location::new(u, Range::default()))
                    }));
                }
            }
        }

        // Cross-file symbol definition: `module.symbol`
        if let Some((module, symbol)) = prefix.rsplit_once('.') {
            let module = module
                .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("");
            let symbol = symbol
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("");
            if !module.is_empty() && !symbol.is_empty() {
                if let Some(path) = self.resolve_module_path(&uri, module) {
                    let target_url = Url::from_file_path(&path).ok();
                    if let Some(u) = target_url {
                        if let Some((line, _)) = self.symbol_location(&path, symbol) {
                            let range = Range::new(Position::new(line, 0), Position::new(line, 0));
                            return Ok(Some(GotoDefinitionResponse::Scalar(Location::new(
                                u, range,
                            ))));
                        }
                    }
                }
            }
        }

        Ok(None)
    }

    async fn signature_help(
        &self,
        params: SignatureHelpParams,
    ) -> LspResult<Option<SignatureHelp>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let Some(text) = self.document_text(&uri) else {
            return Ok(None);
        };
        let Some(line) = text.lines().nth(pos.line as usize) else {
            return Ok(None);
        };
        let prefix: String = line.chars().take(pos.character as usize).collect();

        // Find the innermost open paren to locate the callee.
        let Some(open) = prefix.rfind('(') else {
            return Ok(None);
        };
        let callee = prefix[..open].trim_end();
        if let Some((parts, _)) = rblx_path_before(callee) {
            if parts.len() >= 2 {
                let api = RobloxApi::global();
                let parent: Vec<&str> = parts[..parts.len() - 1]
                    .iter()
                    .map(|s| s.as_str())
                    .collect();
                let member = parts.last().unwrap();
                if let Some(ty) = resolve_rblx_type(api, &parent) {
                    if let Some(m) = api.member(&ty, member) {
                        let params: Vec<ParameterInformation> = m
                            .params
                            .iter()
                            .map(|(n, t)| ParameterInformation {
                                label: ParameterLabel::Simple(format!("{n}: {t}")),
                                documentation: None,
                            })
                            .collect();
                        return Ok(Some(SignatureHelp {
                            signatures: vec![SignatureInformation {
                                label: api.describe_member(m, member),
                                documentation: None,
                                parameters: Some(params),
                                active_parameter: None,
                            }],
                            active_signature: Some(0),
                            active_parameter: None,
                        }));
                    }
                }
            }
        }

        Ok(None)
    }
}

// ---------------------------------------------------------------------------
// Multi-file helpers
// ---------------------------------------------------------------------------

impl Backend {
    /// List available module names (`.xl` file stems) near the given file.
    async fn module_completions(&self, uri: &Url, _prefix: &str) -> Vec<CompletionItem> {
        let Some(dir) = uri
            .to_file_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        else {
            return Vec::new();
        };
        let mut names = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let path = e.path();
                if path
                    .extension()
                    .map(|x| x == "xl" || x == "xlua")
                    .unwrap_or(false)
                {
                    if let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string()) {
                        names.push(stem);
                    }
                }
            }
        }
        names.sort();
        names.dedup();
        names
            .into_iter()
            .map(|n| CompletionItem {
                label: n.clone(),
                kind: Some(CompletionItemKind::MODULE),
                insert_text: Some(n),
                ..Default::default()
            })
            .collect()
    }

    /// Cross-file symbol completions for `module.` access.
    fn cross_file_symbol_completions(&self, _prefix: &str) -> Vec<CompletionItem> {
        let mut items = Vec::new();
        let index = self.index.lock().unwrap();
        for symbols in index.values() {
            for name in symbols.functions.keys() {
                items.push(CompletionItem {
                    label: name.clone(),
                    kind: Some(CompletionItemKind::FUNCTION),
                    ..Default::default()
                });
            }
            for name in &symbols.structs {
                items.push(CompletionItem {
                    label: name.clone(),
                    kind: Some(CompletionItemKind::STRUCT),
                    ..Default::default()
                });
            }
            for name in &symbols.lets {
                items.push(CompletionItem {
                    label: name.clone(),
                    kind: Some(CompletionItemKind::VARIABLE),
                    ..Default::default()
                });
            }
        }
        items
    }

    /// Resolve an `import name` to a file path relative to the importing file.
    fn resolve_module_path(&self, uri: &Url, name: &str) -> Option<PathBuf> {
        let file = uri.to_file_path().ok()?;
        let dir = file.parent()?;
        [
            dir.join(format!("{name}.xl")),
            dir.join(format!("{name}.xlua")),
            dir.join(name).join("init.xl"),
            dir.join(name).join("mod.xl"),
        ]
        .into_iter()
        .find(|candidate| candidate.is_file())
    }

    /// Find the line of a symbol in a file (best-effort, by name).
    fn symbol_location(&self, path: &Path, symbol: &str) -> Option<(u32, u32)> {
        let text = std::fs::read_to_string(path).ok()?;
        for (i, line) in text.lines().enumerate() {
            if line.contains(symbol) {
                return Some((i as u32, 0));
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Start the language server on stdio. This blocks until the client exits.
pub fn run() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime");

    runtime.block_on(async {
        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();
        let (service, socket) = LspService::new(|client| Backend {
            client,
            documents: Mutex::new(HashMap::new()),
            index: Mutex::new(HashMap::new()),
        });
        Server::new(stdin, stdout, socket).serve(service).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_game_players_chain() {
        let api = RobloxApi::global();
        // game -> DataModel -> .Players (service fallback) -> Players
        let ty = resolve_rblx_type(api, &["game", "Players"]).unwrap();
        assert_eq!(ty, "Players");
        // Players.LocalPlayer -> Player
        let ty = resolve_rblx_type(api, &["game", "Players", "LocalPlayer"]).unwrap();
        assert_eq!(ty, "Player");
        // Player.Character -> Model
        let ty = resolve_rblx_type(api, &["game", "Players", "LocalPlayer", "Character"]).unwrap();
        assert_eq!(ty, "Model");
    }

    #[test]
    fn resolves_instance_new() {
        let api = RobloxApi::global();
        let ty = resolve_rblx_type(api, &["Instance"]).unwrap();
        assert_eq!(ty, "Instance");
    }

    #[test]
    fn extracts_rblx_path() {
        let (parts, trailing) = rblx_path_before("let x = rblx.game.Players.").unwrap();
        assert_eq!(parts, vec!["game".to_string(), "Players".to_string()]);
        assert!(trailing);
    }

    #[test]
    fn part_members_available() {
        let api = RobloxApi::global();
        let names = api.member_names("Part");
        assert!(names.iter().any(|n| n == "Position"));
        assert!(names.iter().any(|n| n == "Anchored"));
        assert!(names.iter().any(|n| n == "Touched"));
    }
    #[test]
    fn resolves_instance_new_with_class() {
        let api = RobloxApi::global();
        let ty = resolve_rblx_type(api, &["Instance", "new(\"Part\")"]).unwrap();
        assert_eq!(ty, "Part");
    }
}
