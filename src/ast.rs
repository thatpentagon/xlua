//! Abstract syntax tree for Xlua programs.

use crate::token::Span;

/// A whole source file.
#[derive(Debug, Clone, Default)]
pub struct Program {
    pub imports: Vec<Import>,
    pub structs: Vec<StructDef>,
    pub functions: Vec<FunctionDef>,
    pub statements: Vec<Stmt>,
}

impl Program {
    pub fn new() -> Self {
        Program::default()
    }
}

#[derive(Debug, Clone)]
pub struct Import {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeExpr {
    Named(String),
    Array(Box<TypeExpr>),
    Optional(Box<TypeExpr>),
}

impl TypeExpr {
    pub fn to_luau(&self) -> String {
        match self {
            TypeExpr::Named(n) => type_map(n).to_string(),
            TypeExpr::Array(t) => format!("{{{}}}", t.to_luau()),
            TypeExpr::Optional(t) => format!("{}?", t.to_luau()),
        }
    }
}

/// Map Xlua type names to Luau type names.
fn type_map(name: &str) -> &str {
    match name {
        "number" => "number",
        "string" => "string",
        "boolean" | "bool" => "boolean",
        "nil" | "none" => "nil",
        "any" => "any",
        "int" => "number",
        "float" => "number",
        other => other,
    }
}

#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FunctionDef {
    pub name: String,
    pub params: Vec<Parameter>,
    pub return_type: Option<TypeExpr>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        name: String,
        mutable: bool,
        ty: Option<TypeExpr>,
        value: Expr,
        span: Span,
    },
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    Expr(Expr),
    Return(Option<Expr>),
    If {
        condition: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Vec<Stmt>,
        span: Span,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    For {
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
        body: Vec<Stmt>,
        span: Span,
    },
    ForIn {
        vars: Vec<String>,
        iterable: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    Break,
    Continue,
    StructField(StructDef),
    Function(FunctionDef),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Number(f64),
    String(String),
    Bool(bool),
    Nil,
    Ident(String),
    /// Property / method access via `.` or `:`.
    Access {
        target: Box<Expr>,
        field: String,
        method: bool,
        span: Span,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        span: Span,
    },
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
        span: Span,
    },
    /// A table / struct literal: `Point { x: 1 }` or `{ 1, 2, 3 }`.
    Table {
        entries: Vec<TableEntry>,
        span: Span,
    },
    /// An anonymous function literal.
    Function {
        params: Vec<Parameter>,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `rblx.<path>` — a Roblox API access.
    Rblx {
        path: String,
        span: Span,
    },
    /// `rblx-><event>` — a Roblox event trigger.
    RblxEvent {
        path: String,
        span: Span,
    },
    /// A range expression: `start..end` (exclusive) or `start..=end` (inclusive).
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
        span: Span,
    },
}

impl Expr {
    /// The source span of this expression.
    pub fn span(&self) -> Span {
        match self {
            Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Nil | Expr::Ident(_) => {
                Span::default()
            }
            Expr::Access { span, .. }
            | Expr::Index { span, .. }
            | Expr::Call { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Table { span, .. }
            | Expr::Function { span, .. }
            | Expr::Rblx { span, .. }
            | Expr::RblxEvent { span, .. }
            | Expr::Range { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TableEntry {
    Positional(Expr),
    Named(String, Expr),
}

#[derive(Debug, Clone, Copy)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    And,
    Or,
    Concat,
}

impl BinaryOp {
    pub fn to_luau(&self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Mod => "%",
            BinaryOp::Pow => "^",
            BinaryOp::Eq => "==",
            BinaryOp::NotEq => "~=",
            BinaryOp::Lt => "<",
            BinaryOp::LtEq => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::GtEq => ">=",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
            BinaryOp::Concat => "..",
        }
    }
}
