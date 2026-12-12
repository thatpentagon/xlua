//! Lexer: turns Xlua source text into a stream of tokens.
//!
//! The lexer is indentation-aware. It emits `Newline`, `LBrace` and `RBrace`
//! tokens so the parser can treat brace blocks and indentation blocks the
//! same way. `rblx.` and `rblx->` are lexed as single tokens.

use crate::token::{Span, Token, TokenKind};

pub struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
    /// Stack of indentation widths. Tracks open indentation blocks.
    indent_stack: Vec<usize>,
    /// True when we are at the start of a logical line (leading whitespace).
    at_line_start: bool,
    /// Depth of explicit brace blocks.
    brace_depth: usize,
}

pub struct LexError {
    pub message: String,
    pub span: Span,
}

impl std::fmt::Debug for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LexError({}, line {})", self.message, self.span.line)
    }
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
            indent_stack: vec![0],
            at_line_start: true,
            brace_depth: 0,
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token()?;
            let eof = matches!(tok.kind, TokenKind::Eof);
            tokens.push(tok);
            if eof {
                break;
            }
        }
        Ok(tokens)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek2(&self) -> Option<u8> {
        self.bytes.get(self.pos + 1).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.bytes.get(self.pos).copied();
        if let Some(c) = c {
            self.pos += 1;
            if c == b'\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
        }
        c
    }

    fn span_from(&self, start: usize, start_line: usize, start_col: usize) -> Span {
        Span::new(start, self.pos, start_line, start_col)
    }

    fn next_token(&mut self) -> Result<Token, LexError> {
        // Handle leading indentation at the start of a logical line.
        if self.at_line_start {
            if let Some(tok) = self.handle_indentation()? {
                return Ok(tok);
            }
        }

        let start = self.pos;
        let start_line = self.line;
        let start_col = self.col;

        let c = match self.peek() {
            Some(c) => c,
            None => {
                if let Some(tok) = self.flush_indentation(start, start_line, start_col) {
                    return Ok(tok);
                }
                return Ok(Token::new(
                    TokenKind::Eof,
                    self.span_from(start, start_line, start_col),
                ));
            }
        };

        // Whitespace within a line.
        if c == b' ' || c == b'\t' || c == b'\r' {
            self.bump();
            return self.next_token();
        }

        // Newline.
        if c == b'\n' {
            self.bump();
            self.at_line_start = true;
            return Ok(Token::new(
                TokenKind::Newline,
                self.span_from(start, start_line, start_col),
            ));
        }

        // Comments: `#` to end of line, or `--` to end of line.
        if c == b'#' {
            while let Some(ch) = self.peek() {
                if ch == b'\n' {
                    break;
                }
                self.bump();
            }
            return self.next_token();
        }
        if c == b'-' && self.peek2() == Some(b'-') {
            self.bump();
            self.bump();
            while let Some(ch) = self.peek() {
                if ch == b'\n' {
                    break;
                }
                self.bump();
            }
            return self.next_token();
        }

        // Numbers.
        if c.is_ascii_digit() || (c == b'.' && self.peek2().is_some_and(|d| d.is_ascii_digit())) {
            return self.lex_number(start, start_line, start_col);
        }

        // Strings.
        if c == b'"' || c == b'\'' {
            return self.lex_string(c, start, start_line, start_col);
        }

        // Identifiers and keywords.
        if c.is_ascii_alphabetic() || c == b'_' {
            // `rblx.` and `rblx->` are compound tokens, checked before a
            // plain identifier.
            if c == b'r' {
                if self.starts_with("rblx->") {
                    for _ in 0..6 {
                        self.bump();
                    }
                    return Ok(Token::new(
                        TokenKind::RblxArrow,
                        self.span_from(start, start_line, start_col),
                    ));
                }
                if self.starts_with("rblx.") {
                    for _ in 0..5 {
                        self.bump();
                    }
                    return Ok(Token::new(
                        TokenKind::Rblx,
                        self.span_from(start, start_line, start_col),
                    ));
                }
            }
            return self.lex_ident(start, start_line, start_col);
        }

        // Operators and punctuation.
        self.lex_symbol(start, start_line, start_col)
    }

    fn handle_indentation(&mut self) -> Result<Option<Token>, LexError> {
        let line_start = self.pos;
        let line_start_line = self.line;
        let line_start_col = self.col;

        let mut width = 0usize;
        while let Some(c) = self.peek() {
            match c {
                b' ' => {
                    width += 1;
                    self.bump();
                }
                b'\t' => {
                    width += 4;
                    self.bump();
                }
                _ => break,
            }
        }

        // Blank line or comment-only line: skip without emitting indentation.
        // Blank line, comment-only line, or end of input.
        if matches!(self.peek(), None | Some(b'\n') | Some(b'#')) {
            self.at_line_start = false;
            return Ok(None);
        }
        if self.peek() == Some(b'-') && self.peek2() == Some(b'-') {
            self.at_line_start = false;
            return Ok(None);
        }

        // Inside an explicit brace block, indentation is ignored.
        if self.brace_depth > 0 {
            self.at_line_start = false;
            return Ok(None);
        }

        let current = *self.indent_stack.last().unwrap();

        if width > current {
            self.indent_stack.push(width);
            self.at_line_start = false;
            return Ok(Some(Token::new(
                TokenKind::LBrace,
                Span::new(line_start, self.pos, line_start_line, line_start_col),
            )));
        }

        // Emit closing braces for each dedent level.
        if width < current {
            self.indent_stack.pop();
            self.at_line_start = false;
            return Ok(Some(Token::new(
                TokenKind::RBrace,
                Span::new(line_start, self.pos, line_start_line, line_start_col),
            )));
        }

        self.at_line_start = false;
        Ok(None)
    }

    /// Flush any remaining open indentation blocks at end of input.
    fn flush_indentation(
        &mut self,
        start: usize,
        start_line: usize,
        start_col: usize,
    ) -> Option<Token> {
        if self.brace_depth > 0 {
            return None;
        }
        if self.indent_stack.len() > 1 {
            self.indent_stack.pop();
            return Some(Token::new(
                TokenKind::RBrace,
                Span::new(start, self.pos, start_line, start_col),
            ));
        }
        None
    }

    fn lex_number(
        &mut self,
        start: usize,
        start_line: usize,
        start_col: usize,
    ) -> Result<Token, LexError> {
        let mut has_dot = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.bump();
            } else if c == b'.' && !has_dot && self.peek2() != Some(b'.') {
                has_dot = true;
                self.bump();
            } else if c == b'x' || c == b'X' || c == b'e' || c == b'E' {
                // Hex / exponent — accept and let parse handle it leniently.
                self.bump();
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        let value: f64 = text.parse().map_err(|_| LexError {
            message: format!("invalid number `{text}`"),
            span: self.span_from(start, start_line, start_col),
        })?;
        Ok(Token::new(
            TokenKind::Number(value),
            self.span_from(start, start_line, start_col),
        ))
    }

    fn lex_string(
        &mut self,
        quote: u8,
        start: usize,
        start_line: usize,
        start_col: usize,
    ) -> Result<Token, LexError> {
        self.bump(); // opening quote
        let mut value = String::new();
        while let Some(c) = self.peek() {
            if c == quote {
                self.bump();
                return Ok(Token::new(
                    TokenKind::String(value),
                    self.span_from(start, start_line, start_col),
                ));
            }
            if c == b'\n' {
                return Err(LexError {
                    message: "unterminated string literal".into(),
                    span: self.span_from(start, start_line, start_col),
                });
            }
            if c == b'\\' {
                self.bump();
                match self.peek() {
                    Some(b'n') => {
                        value.push('\n');
                        self.bump();
                    }
                    Some(b't') => {
                        value.push('\t');
                        self.bump();
                    }
                    Some(b'r') => {
                        value.push('\r');
                        self.bump();
                    }
                    Some(b'\\') => {
                        value.push('\\');
                        self.bump();
                    }
                    Some(b'"') => {
                        value.push('"');
                        self.bump();
                    }
                    Some(b'\'') => {
                        value.push('\'');
                        self.bump();
                    }
                    Some(other) => {
                        value.push('\\');
                        value.push(other as char);
                        self.bump();
                    }
                    None => break,
                }
            } else {
                value.push(c as char);
                self.bump();
            }
        }
        Err(LexError {
            message: "unterminated string literal".into(),
            span: self.span_from(start, start_line, start_col),
        })
    }

    fn lex_ident(
        &mut self,
        start: usize,
        start_line: usize,
        start_col: usize,
    ) -> Result<Token, LexError> {
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == b'_' {
                self.bump();
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        let kind = match text {
            "func" => TokenKind::Func,
            "return" => TokenKind::Return,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "struct" => TokenKind::Struct,
            "import" => TokenKind::Import,
            "let" => TokenKind::Let,
            "const" => TokenKind::Const,
            "nil" => TokenKind::Nil,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            _ => TokenKind::Ident(text.to_string()),
        };
        Ok(Token::new(
            kind,
            self.span_from(start, start_line, start_col),
        ))
    }

    fn lex_symbol(
        &mut self,
        start: usize,
        start_line: usize,
        start_col: usize,
    ) -> Result<Token, LexError> {
        let c = self.peek().unwrap();
        let two = self.peek2();

        let kind = match (c, two) {
            (b'+', Some(b'+')) => {
                self.bump();
                self.bump();
                TokenKind::Concat
            }
            (b'+', _) => {
                self.bump();
                TokenKind::Plus
            }
            (b'-', Some(b'>')) => {
                self.bump();
                self.bump();
                TokenKind::Arrow
            }
            (b'-', _) => {
                self.bump();
                TokenKind::Minus
            }
            (b'*', _) => {
                self.bump();
                TokenKind::Star
            }
            (b'/', _) => {
                self.bump();
                TokenKind::Slash
            }
            (b'%', _) => {
                self.bump();
                TokenKind::Percent
            }
            (b'^', _) => {
                self.bump();
                TokenKind::Caret
            }
            (b'=', Some(b'=')) => {
                self.bump();
                self.bump();
                TokenKind::EqEq
            }
            (b'=', Some(b'>')) => {
                self.bump();
                self.bump();
                TokenKind::FatArrow
            }
            (b'=', _) => {
                self.bump();
                TokenKind::Eq
            }
            (b'!', Some(b'=')) => {
                self.bump();
                self.bump();
                TokenKind::NotEq
            }
            (b'!', _) => {
                self.bump();
                TokenKind::Not
            }
            (b'<', Some(b'=')) => {
                self.bump();
                self.bump();
                TokenKind::LtEq
            }
            (b'<', _) => {
                self.bump();
                TokenKind::Lt
            }
            (b'>', Some(b'=')) => {
                self.bump();
                self.bump();
                TokenKind::GtEq
            }
            (b'>', _) => {
                self.bump();
                TokenKind::Gt
            }
            (b'&', Some(b'&')) => {
                self.bump();
                self.bump();
                TokenKind::And
            }
            (b'|', Some(b'|')) => {
                self.bump();
                self.bump();
                TokenKind::Or
            }
            (b'(', _) => {
                self.bump();
                TokenKind::LParen
            }
            (b')', _) => {
                self.bump();
                TokenKind::RParen
            }
            (b'{', _) => {
                self.bump();
                self.brace_depth += 1;
                TokenKind::LBrace
            }
            (b'}', _) => {
                self.bump();
                if self.brace_depth > 0 {
                    self.brace_depth -= 1;
                }
                TokenKind::RBrace
            }
            (b'[', _) => {
                self.bump();
                TokenKind::LBracket
            }
            (b']', _) => {
                self.bump();
                TokenKind::RBracket
            }
            (b',', _) => {
                self.bump();
                TokenKind::Comma
            }
            (b'.', Some(b'.')) => {
                // Distinguish `..=` (inclusive range) from `..` (exclusive).
                if self.starts_with("..=") {
                    self.bump();
                    self.bump();
                    self.bump();
                    TokenKind::DotDotEq
                } else {
                    self.bump();
                    self.bump();
                    TokenKind::DotDot
                }
            }
            (b'.', _) => {
                self.bump();
                TokenKind::Dot
            }
            (b':', _) => {
                self.bump();
                TokenKind::Colon
            }
            _ => {
                return Err(LexError {
                    message: format!("unexpected character `{}`", c as char),
                    span: self.span_from(start, start_line, start_col),
                })
            }
        };

        Ok(Token::new(
            kind,
            self.span_from(start, start_line, start_col),
        ))
    }

    fn starts_with(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_keywords_and_operators() {
        let l = Lexer::new("func add(a, b) {\n    return a && b || !c\n}\n");
        let toks = l.tokenize().unwrap();
        let kinds: Vec<&TokenKind> = toks.iter().map(|t| &t.kind).collect();
        assert!(kinds.contains(&&TokenKind::Func));
        assert!(kinds.contains(&&TokenKind::And));
        assert!(kinds.contains(&&TokenKind::Or));
        assert!(kinds.contains(&&TokenKind::Not));
    }

    #[test]
    fn lexes_rblx_tokens() {
        let l = Lexer::new("rblx.game.Players rblx->Touched");
        let toks = l.tokenize().unwrap();
        assert!(toks.iter().any(|t| matches!(t.kind, TokenKind::Rblx)));
        assert!(toks.iter().any(|t| matches!(t.kind, TokenKind::RblxArrow)));
    }

    #[test]
    fn lexes_indentation() {
        let l = Lexer::new("if x {\n    y\n}\n");
        let toks = l.tokenize().unwrap();
        assert!(toks.iter().any(|t| matches!(t.kind, TokenKind::LBrace)));
        assert!(toks.iter().any(|t| matches!(t.kind, TokenKind::RBrace)));
    }
}
