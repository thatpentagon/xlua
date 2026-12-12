//! Token definitions for the Xlua lexer.

/// A span of source text, expressed as byte offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub fn new(start: usize, end: usize, line: usize, col: usize) -> Self {
        Span {
            start,
            end,
            line,
            col,
        }
    }
}

/// The kind of a lexical token.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals
    Number(f64),
    String(String),
    Ident(String),

    // Keywords
    Func,
    Return,
    If,
    Else,
    While,
    For,
    In,
    Struct,
    Import,
    Let,
    Const,
    Nil,
    True,
    False,
    Break,
    Continue,

    // Operators / punctuation
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Eq,    // =
    EqEq,  // ==
    NotEq, // !=
    Lt,    // <
    LtEq,  // <=
    Gt,    // >
    GtEq,  // >=
    And,   // &&
    Or,    // ||
    Not,   // !
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Dot,
    Colon,
    Concat,    // ++
    DotDot,    // ..  (range, exclusive)
    DotDotEq,  // ..= (range, inclusive)
    Arrow,     // ->
    FatArrow,  // =>
    Rblx,      // rblx.
    RblxArrow, // rblx->
    Newline,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Token { kind, span }
    }
}

/// Human-readable description of a token kind, used in error messages.
pub fn describe(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Number(n) => format!("number `{n}`"),
        TokenKind::String(s) => format!("string `{s}`"),
        TokenKind::Ident(s) => format!("identifier `{s}`"),
        TokenKind::Func => "`func`".into(),
        TokenKind::Return => "`return`".into(),
        TokenKind::If => "`if`".into(),
        TokenKind::Else => "`else`".into(),
        TokenKind::While => "`while`".into(),
        TokenKind::For => "`for`".into(),
        TokenKind::In => "`in`".into(),
        TokenKind::Struct => "`struct`".into(),
        TokenKind::Import => "`import`".into(),
        TokenKind::Let => "`let`".into(),
        TokenKind::Const => "`const`".into(),
        TokenKind::Nil => "`nil`".into(),
        TokenKind::True => "`true`".into(),
        TokenKind::False => "`false`".into(),
        TokenKind::Break => "`break`".into(),
        TokenKind::Continue => "`continue`".into(),
        TokenKind::Plus => "`+`".into(),
        TokenKind::Minus => "`-`".into(),
        TokenKind::Star => "`*`".into(),
        TokenKind::Slash => "`/`".into(),
        TokenKind::Percent => "`%`".into(),
        TokenKind::Caret => "`^`".into(),
        TokenKind::Eq => "`=`".into(),
        TokenKind::EqEq => "`==`".into(),
        TokenKind::NotEq => "`!=`".into(),
        TokenKind::Lt => "`<`".into(),
        TokenKind::LtEq => "`<=`".into(),
        TokenKind::Gt => "`>`".into(),
        TokenKind::GtEq => "`>=`".into(),
        TokenKind::And => "`&&`".into(),
        TokenKind::Or => "`||`".into(),
        TokenKind::Not => "`!`".into(),
        TokenKind::LParen => "`(`".into(),
        TokenKind::RParen => "`)`".into(),
        TokenKind::LBrace => "`{`".into(),
        TokenKind::RBrace => "`}`".into(),
        TokenKind::LBracket => "`[`".into(),
        TokenKind::RBracket => "`]`".into(),
        TokenKind::Comma => "`,`".into(),
        TokenKind::Dot => "`.`".into(),
        TokenKind::Colon => "`:`".into(),
        TokenKind::Concat => "`++`".into(),
        TokenKind::DotDot => "`..`".into(),
        TokenKind::DotDotEq => "`..=`".into(),
        TokenKind::Arrow => "`->`".into(),
        TokenKind::FatArrow => "`=>`".into(),
        TokenKind::Rblx => "`rblx.`".into(),
        TokenKind::RblxArrow => "`rblx->`".into(),
        TokenKind::Newline => "newline".into(),
        TokenKind::Eof => "end of file".into(),
    }
}
