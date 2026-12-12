//! Recursive-descent parser producing an AST from a token stream.

use crate::ast::*;
use crate::lexer::Lexer;
use crate::token::{describe, Span, Token, TokenKind};

pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl std::fmt::Debug for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ParseError({}, line {})", self.message, self.span.line)
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(src: &str) -> Result<Self, ParseError> {
        let tokens = Lexer::new(src).tokenize().map_err(|e| ParseError {
            message: e.message,
            span: e.span,
        })?;
        Ok(Parser { tokens, pos: 0 })
    }

    fn peek(&self) -> &TokenKind {
        &self.tokens[self.pos].kind
    }

    fn peek_n(&self, n: usize) -> &TokenKind {
        let idx = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[idx].kind
    }

    fn advance(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if !matches!(t.kind, TokenKind::Eof) {
            self.pos += 1;
        }
        t
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.peek() == kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind) -> Result<Token, ParseError> {
        if self.at(kind) {
            Ok(self.advance())
        } else {
            Err(self.error_here(format!(
                "expected {} but found {}",
                describe(kind),
                describe(self.peek())
            )))
        }
    }

    fn error_here(&self, message: String) -> ParseError {
        let span = self.tokens[self.pos].span;
        ParseError { message, span }
    }

    fn skip_newlines(&mut self) {
        while self.at(&TokenKind::Newline) {
            self.advance();
        }
    }

    fn peek_ident(&self) -> Option<String> {
        match self.peek() {
            TokenKind::Ident(s) => Some(s.clone()),
            _ => None,
        }
    }

    // ----- program -----

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut program = Program::new();
        self.skip_newlines();
        while !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Eof) {
                break;
            }
            match self.peek() {
                TokenKind::Import => {
                    let import = self.parse_import()?;
                    program.imports.push(import);
                }
                TokenKind::Struct => {
                    let s = self.parse_struct()?;
                    program.structs.push(s);
                }
                TokenKind::Func => {
                    let f = self.parse_function()?;
                    program.functions.push(f);
                }
                _ => {
                    let stmt = self.parse_statement()?;
                    program.statements.push(stmt);
                }
            }
            self.skip_newlines();
        }
        Ok(program)
    }

    fn parse_import(&mut self) -> Result<Import, ParseError> {
        let start = self.expect(&TokenKind::Import)?;
        let name = match self.peek() {
            TokenKind::Ident(s) => s.clone(),
            TokenKind::String(s) => s.clone(),
            _ => return Err(self.error_here("expected a module name after `import`".into())),
        };
        self.advance();
        let end = self.tokens[self.pos - 1].span;
        Ok(Import {
            name,
            span: Span::new(start.span.start, end.end, start.span.line, start.span.col),
        })
    }

    fn parse_struct(&mut self) -> Result<StructDef, ParseError> {
        let start = self.expect(&TokenKind::Struct)?;
        let name = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a struct name".into())),
        };
        self.skip_newlines();
        self.expect(&TokenKind::LBrace)?;
        self.skip_newlines();
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::RBrace) {
                break;
            }
            let field = self.parse_field()?;
            fields.push(field);
            self.skip_newlines();
            if self.eat(&TokenKind::Comma) {
                self.skip_newlines();
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(StructDef {
            name,
            fields,
            span: start.span,
        })
    }

    fn parse_field(&mut self) -> Result<Field, ParseError> {
        let name = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a field name".into())),
        };
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let span = self.tokens[self.pos - 1].span;
        Ok(Field { name, ty, span })
    }

    fn parse_type(&mut self) -> Result<TypeExpr, ParseError> {
        let name = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a type name".into())),
        };
        let mut ty = TypeExpr::Named(name);
        if self.eat(&TokenKind::LBracket) {
            self.expect(&TokenKind::RBracket)?;
            ty = TypeExpr::Array(Box::new(ty));
        }
        if self.eat(&TokenKind::Not) {
            // `T!` means optional — a friendly shorthand.
            ty = TypeExpr::Optional(Box::new(ty));
        }
        Ok(ty)
    }

    fn parse_function(&mut self) -> Result<FunctionDef, ParseError> {
        let start = self.expect(&TokenKind::Func)?;
        let name = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a function name".into())),
        };
        let (params, return_type) = self.parse_params_and_return()?;
        self.skip_newlines();
        let body = self.parse_block()?;
        Ok(FunctionDef {
            name,
            params,
            return_type,
            body,
            span: start.span,
        })
    }

    fn parse_params_and_return(
        &mut self,
    ) -> Result<(Vec<Parameter>, Option<TypeExpr>), ParseError> {
        self.expect(&TokenKind::LParen)?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::RParen) {
                break;
            }
            let p = self.parse_parameter()?;
            params.push(p);
            self.skip_newlines();
            if self.eat(&TokenKind::Comma) {
                self.skip_newlines();
            }
        }
        self.expect(&TokenKind::RParen)?;
        let return_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        Ok((params, return_type))
    }

    fn parse_parameter(&mut self) -> Result<Parameter, ParseError> {
        let name = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a parameter name".into())),
        };
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let span = self.tokens[self.pos - 1].span;
        Ok(Parameter { name, ty, span })
    }

    /// Parse a block: either an explicit `{ ... }` or an indentation block
    /// (which the lexer already turned into brace tokens).
    fn parse_block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.skip_newlines();
        if self.eat(&TokenKind::LBrace) {
            let mut stmts = Vec::new();
            self.skip_newlines();
            while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                self.skip_newlines();
                if self.at(&TokenKind::RBrace) {
                    break;
                }
                let s = self.parse_statement()?;
                stmts.push(s);
                self.skip_newlines();
            }
            self.expect(&TokenKind::RBrace)?;
            Ok(stmts)
        } else {
            // Single-statement block (e.g. `if x: y()`).
            let s = self.parse_statement()?;
            Ok(vec![s])
        }
    }

    fn parse_statement(&mut self) -> Result<Stmt, ParseError> {
        match self.peek() {
            TokenKind::Let | TokenKind::Const => self.parse_let(),
            TokenKind::Return => self.parse_return(),
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::For => self.parse_for(),
            TokenKind::Break => {
                self.advance();
                Ok(Stmt::Break)
            }
            TokenKind::Continue => {
                self.advance();
                Ok(Stmt::Continue)
            }
            TokenKind::Struct => {
                let s = self.parse_struct()?;
                Ok(Stmt::StructField(s))
            }
            TokenKind::Func => {
                let f = self.parse_function()?;
                Ok(Stmt::Function(f))
            }
            _ => self.parse_expression_statement(),
        }
    }

    fn parse_let(&mut self) -> Result<Stmt, ParseError> {
        let mutable = self.at(&TokenKind::Let);
        let start = self.advance();
        let name = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a variable name".into())),
        };
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq)?;
        let value = self.parse_expression(true)?;
        Ok(Stmt::Let {
            name,
            mutable,
            ty,
            value,
            span: start.span,
        })
    }

    fn parse_return(&mut self) -> Result<Stmt, ParseError> {
        self.advance();
        // If the next token ends the statement, it's a bare return.
        if self.at(&TokenKind::Newline) || self.at(&TokenKind::RBrace) || self.at(&TokenKind::Eof) {
            return Ok(Stmt::Return(None));
        }
        let value = self.parse_expression(true)?;
        Ok(Stmt::Return(Some(value)))
    }

    fn parse_if(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let condition = self.parse_expression(false)?;
        self.skip_newlines();
        let then_branch = self.parse_block()?;
        self.skip_newlines();
        let else_branch = if self.eat(&TokenKind::Else) {
            self.skip_newlines();
            if self.at(&TokenKind::If) {
                vec![self.parse_if()?]
            } else {
                self.parse_block()?
            }
        } else {
            Vec::new()
        };
        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
            span: start.span,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let condition = self.parse_expression(false)?;
        self.skip_newlines();
        let body = self.parse_block()?;
        Ok(Stmt::While {
            condition,
            body,
            span: start.span,
        })
    }

    fn parse_for(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance();
        let var = match self.peek_ident() {
            Some(n) => {
                self.advance();
                n
            }
            None => return Err(self.error_here("expected a loop variable".into())),
        };
        self.expect(&TokenKind::In)?;
        let iterable = self.parse_expression(false)?;
        self.skip_newlines();
        let body = self.parse_block()?;

        // `for i in range(a, b)` -> numeric for; otherwise generic for-in.
        if let Expr::Call { callee, args, .. } = &iterable {
            if let Expr::Ident(name) = callee.as_ref() {
                if name == "range" {
                    let start_expr = args.first().cloned().unwrap_or(Expr::Number(0.0));
                    let end_expr = args.get(1).cloned().unwrap_or(Expr::Number(0.0));
                    let step_expr = args.get(2).cloned();
                    return Ok(Stmt::For {
                        var,
                        start: start_expr,
                        end: end_expr,
                        step: step_expr,
                        body,
                        span: start.span,
                    });
                }
            }
        }

        // `for i in a..b` / `for i in a..=b` -> numeric for.
        if let Expr::Range {
            start: s,
            end: e,
            inclusive,
            ..
        } = &iterable
        {
            // Exclusive ranges iterate to `end - 1`; inclusive ranges to `end`.
            let end_expr = if *inclusive {
                (**e).clone()
            } else {
                Expr::Binary {
                    left: e.clone(),
                    op: BinaryOp::Sub,
                    right: Box::new(Expr::Number(1.0)),
                    span: iterable.span(),
                }
            };
            return Ok(Stmt::For {
                var,
                start: (**s).clone(),
                end: end_expr,
                step: None,
                body,
                span: start.span,
            });
        }

        Ok(Stmt::ForIn {
            vars: vec![var],
            iterable,
            body,
            span: start.span,
        })
    }

    fn parse_expression_statement(&mut self) -> Result<Stmt, ParseError> {
        let expr = self.parse_expression(true)?;
        let span = self.tokens[self.pos.saturating_sub(1)].span;
        // Assignment: `<target> = <value>`
        if self.eat(&TokenKind::Eq) {
            let value = self.parse_expression(true)?;
            return Ok(Stmt::Assign {
                target: expr,
                value,
                span,
            });
        }
        Ok(Stmt::Expr(expr))
    }

    // ----- expressions -----

    pub fn parse_expression(&mut self, allow_struct: bool) -> Result<Expr, ParseError> {
        self.parse_binary(0, allow_struct)
    }

    fn parse_binary(&mut self, min_prec: u8, allow_struct: bool) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary(allow_struct)?;

        loop {
            // Ranges bind loosest (precedence 0): `a..b`, `a..=b`.
            let range_inclusive = match self.peek() {
                TokenKind::DotDot => Some(false),
                TokenKind::DotDotEq => Some(true),
                _ => None,
            };
            if let Some(inclusive) = range_inclusive {
                if 0 < min_prec {
                    break;
                }
                self.advance();
                let right = self.parse_binary(1, allow_struct)?;
                let span = self.tokens[self.pos.saturating_sub(1)].span;
                left = Expr::Range {
                    start: Box::new(left),
                    end: Box::new(right),
                    inclusive,
                    span,
                };
                continue;
            }

            let (op, prec) = match self.peek() {
                TokenKind::Or => (BinaryOp::Or, 1),
                TokenKind::And => (BinaryOp::And, 2),
                TokenKind::EqEq => (BinaryOp::Eq, 3),
                TokenKind::NotEq => (BinaryOp::NotEq, 3),
                TokenKind::Lt => (BinaryOp::Lt, 3),
                TokenKind::LtEq => (BinaryOp::LtEq, 3),
                TokenKind::Gt => (BinaryOp::Gt, 3),
                TokenKind::GtEq => (BinaryOp::GtEq, 3),
                TokenKind::Concat => (BinaryOp::Concat, 4),
                TokenKind::Plus => (BinaryOp::Add, 5),
                TokenKind::Minus => (BinaryOp::Sub, 5),
                TokenKind::Star => (BinaryOp::Mul, 6),
                TokenKind::Slash => (BinaryOp::Div, 6),
                TokenKind::Percent => (BinaryOp::Mod, 6),
                TokenKind::Caret => (BinaryOp::Pow, 7),
                _ => break,
            };
            if prec < min_prec {
                break;
            }
            self.advance();
            let right = self.parse_binary(prec + 1, allow_struct)?;
            let span = self.tokens[self.pos.saturating_sub(1)].span;
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(right),
                span,
            };
        }

        Ok(left)
    }

    fn parse_unary(&mut self, allow_struct: bool) -> Result<Expr, ParseError> {
        match self.peek() {
            TokenKind::Not => {
                let t = self.advance();
                let expr = self.parse_unary(allow_struct)?;
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                    span: t.span,
                })
            }
            TokenKind::Minus => {
                let t = self.advance();
                let expr = self.parse_unary(allow_struct)?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                    span: t.span,
                })
            }
            _ => self.parse_postfix(allow_struct),
        }
    }

    fn parse_postfix(&mut self, allow_struct: bool) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                TokenKind::Dot => {
                    self.advance();
                    let field = self.expect_ident_for_access()?;
                    let span = self.tokens[self.pos.saturating_sub(1)].span;
                    expr = Expr::Access {
                        target: Box::new(expr),
                        field,
                        method: false,
                        span,
                    };
                }
                TokenKind::Colon => {
                    // Method call: obj:method(args)
                    self.advance();
                    let field = self.expect_ident_for_access()?;
                    let span = self.tokens[self.pos.saturating_sub(1)].span;
                    expr = Expr::Access {
                        target: Box::new(expr),
                        field,
                        method: true,
                        span,
                    };
                }
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expression(true)?;
                    self.expect(&TokenKind::RBracket)?;
                    let span = self.tokens[self.pos.saturating_sub(1)].span;
                    expr = Expr::Index {
                        target: Box::new(expr),
                        index: Box::new(index),
                        span,
                    };
                }
                TokenKind::LParen => {
                    self.advance();
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        self.skip_newlines();
                        if self.at(&TokenKind::RParen) {
                            break;
                        }
                        args.push(self.parse_expression(true)?);
                        self.skip_newlines();
                        if self.eat(&TokenKind::Comma) {
                            self.skip_newlines();
                        }
                    }
                    self.expect(&TokenKind::RParen)?;
                    let span = self.tokens[self.pos.saturating_sub(1)].span;
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        args,
                        span,
                    };
                }
                // Struct instantiation: `Point { x = 1 }` — only allowed in
                // value position and when the current expression is a bare
                // identifier. The type name is dropped; the value becomes a
                // plain table.
                TokenKind::LBrace if allow_struct && matches!(expr, Expr::Ident(_)) => {
                    let table = self.parse_table_literal()?;
                    expr = table;
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn expect_ident_for_access(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            TokenKind::Ident(s) => {
                let s = s.clone();
                self.advance();
                Ok(s)
            }
            _ => Err(self.error_here("expected a field name".into())),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let t = self.peek().clone();
        match t {
            TokenKind::Number(n) => {
                self.advance();
                Ok(Expr::Number(n))
            }
            TokenKind::String(s) => {
                self.advance();
                Ok(Expr::String(s))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::Nil => {
                self.advance();
                Ok(Expr::Nil)
            }
            TokenKind::Ident(name) => {
                self.advance();
                // Struct/table literal: `Point { ... }` or `{ ... }` handled below.
                Ok(Expr::Ident(name))
            }
            TokenKind::LBrace => self.parse_table_literal(),
            TokenKind::LParen => {
                self.advance();
                let e = self.parse_expression(true)?;
                self.expect(&TokenKind::RParen)?;
                Ok(e)
            }
            TokenKind::Func => self.parse_anonymous_function(),
            TokenKind::Rblx => {
                let span = self.advance().span;
                let path = self.parse_rblx_path()?;
                Ok(Expr::Rblx { path, span })
            }
            TokenKind::RblxArrow => {
                let span = self.advance().span;
                let path = self.parse_rblx_path()?;
                Ok(Expr::RblxEvent { path, span })
            }
            _ => Err(self.error_here(format!("unexpected {}", describe(&t)))),
        }
    }

    /// Parse a dotted path following `rblx.` / `rblx->`.
    fn parse_rblx_path(&mut self) -> Result<String, ParseError> {
        let mut path = String::new();
        // The first identifier is required.
        let first = match self.peek_ident() {
            Some(n) => n,
            None => return Err(self.error_here("expected a Roblox API path".into())),
        };
        self.advance();
        path.push_str(&first);
        while self.eat(&TokenKind::Dot) {
            let part = self.expect_ident_for_access()?;
            path.push('.');
            path.push_str(&part);
        }
        Ok(path)
    }

    fn parse_table_literal(&mut self) -> Result<Expr, ParseError> {
        let start = self.expect(&TokenKind::LBrace)?;
        self.skip_newlines();
        let mut entries = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::RBrace) {
                break;
            }
            // Named entry: `name: value` or `name = value`
            if let TokenKind::Ident(name) = self.peek().clone() {
                if matches!(self.peek_n(1), TokenKind::Colon | TokenKind::Eq) {
                    self.advance();
                    self.advance();
                    let value = self.parse_expression(true)?;
                    entries.push(TableEntry::Named(name, value));
                    self.skip_newlines();
                    if self.eat(&TokenKind::Comma) {
                        self.skip_newlines();
                    }
                    continue;
                }
            }
            let value = self.parse_expression(true)?;
            entries.push(TableEntry::Positional(value));
            self.skip_newlines();
            if self.eat(&TokenKind::Comma) {
                self.skip_newlines();
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Expr::Table {
            entries,
            span: start.span,
        })
    }

    fn parse_anonymous_function(&mut self) -> Result<Expr, ParseError> {
        let start = self.expect(&TokenKind::Func)?;
        let (params, _return_type) = self.parse_params_and_return()?;
        self.skip_newlines();
        let body = self.parse_block()?;
        Ok(Expr::Function {
            params,
            body,
            span: start.span,
        })
    }
}

/// Parse a full Xlua source file into a `Program`.
pub fn parse(src: &str) -> Result<Program, ParseError> {
    let mut parser = Parser::new(src)?;
    parser.parse_program()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_function_with_braces() {
        let src = "func add(a, b) {\n    return a + b\n}\n";
        let p = parse(src).unwrap();
        assert_eq!(p.functions.len(), 1);
        assert_eq!(p.functions[0].name, "add");
    }

    #[test]
    fn parses_function_with_indentation() {
        let src = "func greet(name)\n    return \"hi \" ++ name\n";
        let p = parse(src).unwrap();
        assert_eq!(p.functions.len(), 1);
    }

    #[test]
    fn parses_struct() {
        let src = "struct Point {\n    x: number\n    y: number\n}\n";
        let p = parse(src).unwrap();
        assert_eq!(p.structs.len(), 1);
        assert_eq!(p.structs[0].fields.len(), 2);
    }

    #[test]
    fn parses_import() {
        let p = parse("import utils\n").unwrap();
        assert_eq!(p.imports.len(), 1);
        assert_eq!(p.imports[0].name, "utils");
    }

    #[test]
    fn parses_logical_operators() {
        let p = parse("let x = a && b || !c\n").unwrap();
        assert_eq!(p.statements.len(), 1);
    }

    #[test]
    fn parses_rblx_api() {
        let p = parse("let players = rblx.game.Players\n").unwrap();
        assert_eq!(p.statements.len(), 1);
    }

    #[test]
    fn parses_for_range() {
        let p = parse("for i in range(1, 10) {\n    print(i)\n}\n").unwrap();
        assert_eq!(p.statements.len(), 1);
    }
}
