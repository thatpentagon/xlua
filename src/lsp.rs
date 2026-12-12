//! Language server (LSP) for Xlua.
//!
//! Provides diagnostics (syntax errors), hover help, and keyword/API
//! completion. Run it as a standalone binary or via `xlua lsp`.

use std::collections::HashMap;
use std::sync::Mutex;

use tower_lsp::jsonrpc::Result as LspResult;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

use crate::lexer::Lexer;
use crate::token::TokenKind;

#[derive(Debug)]
struct Backend {
    client: Client,
    documents: Mutex<HashMap<Url, String>>,
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> LspResult<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![".".to_string(), "r".to_string()]),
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
        self.documents.lock().unwrap().insert(
            params.text_document.uri.clone(),
            params.text_document.text.clone(),
        );
        self.publish_diagnostics(params.text_document.uri, &params.text_document.text)
            .await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let text = params.content_changes.into_iter().last().map(|c| c.text);
        if let Some(text) = text {
            self.documents
                .lock()
                .unwrap()
                .insert(params.text_document.uri.clone(), text.clone());
            self.publish_diagnostics(params.text_document.uri, &text)
                .await;
        }
    }

    async fn hover(&self, params: HoverParams) -> LspResult<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let text = self.get_text(&uri);
        let Some(text) = text else {
            return Ok(None);
        };

        let line = text.lines().nth(pos.line as usize).unwrap_or("");
        let token = token_at_line(line);
        let contents = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: format!("```xlua\n{}\n```", token_hint(&token)),
        });
        Ok(Some(Hover {
            contents,
            range: None,
        }))
    }

    async fn completion(&self, _params: CompletionParams) -> LspResult<Option<CompletionResponse>> {
        let items = keyword_completions();
        Ok(Some(CompletionResponse::Array(items)))
    }
}

impl Backend {
    fn get_text(&self, uri: &Url) -> Option<String> {
        self.documents.lock().unwrap().get(uri).cloned()
    }

    async fn publish_diagnostics(&self, uri: Url, text: &str) {
        let diagnostics = match Lexer::new(text).tokenize() {
            Ok(_) => Vec::new(),
            Err(e) => vec![Diagnostic {
                range: Range {
                    start: Position {
                        line: (e.span.line as u32).saturating_sub(1),
                        character: e.span.col as u32,
                    },
                    end: Position {
                        line: (e.span.line as u32).saturating_sub(1),
                        character: (e.span.col as u32) + 1,
                    },
                },
                severity: Some(DiagnosticSeverity::ERROR),
                message: e.message,
                ..Default::default()
            }],
        };
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
    }
}

fn token_at_line(line: &str) -> String {
    let toks = Lexer::new(line).tokenize().unwrap_or_default();
    toks.iter()
        .find(|t| !matches!(t.kind, TokenKind::Eof | TokenKind::Newline))
        .map(|t| crate::token::describe(&t.kind))
        .unwrap_or_else(|| "line".to_string())
}

fn token_hint(token: &str) -> String {
    format!("You are looking at: {token}")
}

fn keyword_completions() -> Vec<CompletionItem> {
    let keywords = [
        ("func", "Define a function"),
        ("struct", "Define a struct / type"),
        ("import", "Import another module"),
        ("let", "Declare a variable"),
        ("const", "Declare a constant"),
        ("if", "Conditional branch"),
        ("else", "Alternative branch"),
        ("while", "While loop"),
        ("for", "For loop"),
        ("return", "Return a value"),
        ("rblx.", "Roblox API call"),
        ("rblx->", "Roblox event trigger"),
    ];
    keywords
        .iter()
        .map(|(label, detail)| CompletionItem {
            label: label.to_string(),
            kind: Some(CompletionItemKind::KEYWORD),
            detail: Some(detail.to_string()),
            insert_text: Some(label.to_string()),
            ..Default::default()
        })
        .collect()
}

/// Start the language server on stdio. This blocks until the client exits.
pub fn run() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime");

    runtime.block_on(async {
        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();
        let (service, socket) = LspService::new(|client| Backend {
            client,
            documents: Mutex::new(HashMap::new()),
        });
        Server::new(stdin, stdout, socket).serve(service).await;
    });
}
