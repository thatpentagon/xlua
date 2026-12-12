//! Xlua: a friendly transpiler from a Python-like language to Roblox Luau.
//!
//! # Modules
//! - [`lexer`]: source text -> tokens
//! - [`parser`]: tokens -> AST
//! - [`codegen`]: AST -> Luau
//! - [`compiler`]: orchestration, imports, multi-threaded builds
//! - [`roblox`]: Roblox Studio project file integration

pub mod ast;
pub mod codegen;
pub mod compiler;
pub mod lexer;
pub mod lsp;
pub mod parser;
pub mod roblox;
pub mod roblox_api;
pub mod token;

pub use codegen::transpile;
pub use compiler::compile_file;
pub use parser::parse;

/// The file extension Xlua source files use.
pub const FILE_EXTENSION: &str = "xl";
