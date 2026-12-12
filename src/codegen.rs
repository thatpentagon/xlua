//! Code generation: turns an AST into Luau source code.

use crate::ast::*;

#[derive(Default)]
pub struct Codegen {
    output: String,
    indent: usize,
}

impl Codegen {
    pub fn new() -> Self {
        Codegen::default()
    }

    fn line(&mut self, text: &str) {
        for _ in 0..self.indent {
            self.output.push_str("    ");
        }
        self.output.push_str(text);
        self.output.push('\n');
    }

    pub fn generate(mut self, program: &Program) -> String {
        // Structs become Luau type definitions.
        for s in &program.structs {
            self.emit_struct(s);
            self.output.push('\n');
        }

        // Functions.
        for f in &program.functions {
            self.emit_function(f, true);
            self.output.push('\n');
        }

        // Top-level statements.
        for stmt in &program.statements {
            self.emit_stmt(stmt);
        }

        self.output
    }

    fn emit_struct(&mut self, s: &StructDef) {
        let fields: Vec<String> = s
            .fields
            .iter()
            .map(|f| match &f.ty {
                Some(t) => format!("{}: {}", f.name, t.to_luau()),
                None => format!("{}: any", f.name),
            })
            .collect();
        self.line(&format!(
            "export type {} = {{ {} }}",
            s.name,
            fields.join(", ")
        ));
    }

    fn emit_function(&mut self, f: &FunctionDef, top_level: bool) {
        let params = self.format_params(&f.params);
        let ret = match &f.return_type {
            Some(t) => format!(": {}", t.to_luau()),
            None => String::new(),
        };
        if top_level {
            self.line(&format!("local function {}({}){}", f.name, params, ret));
        } else {
            self.line(&format!("function {}({}){}", f.name, params, ret));
        }
        self.indent += 1;
        for stmt in &f.body {
            self.emit_stmt(stmt);
        }
        self.indent -= 1;
        self.line("end");
    }

    fn format_params(&self, params: &[Parameter]) -> String {
        params
            .iter()
            .map(|p| match &p.ty {
                Some(t) => format!("{}: {}", p.name, t.to_luau()),
                None => p.name.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn emit_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                name, value, ty, ..
            } => {
                let ty_part = match ty {
                    Some(t) => format!(": {}", t.to_luau()),
                    None => String::new(),
                };
                let v = self.expr(value);
                self.line(&format!("local {}{} = {}", name, ty_part, v));
            }
            Stmt::Assign { target, value, .. } => {
                let t = self.expr(target);
                let v = self.expr(value);
                self.line(&format!("{} = {}", t, v));
            }
            Stmt::Expr(e) => {
                let s = self.expr(e);
                self.line(&s);
            }
            Stmt::Return(None) => self.line("return"),
            Stmt::Return(Some(e)) => {
                let s = self.expr(e);
                self.line(&format!("return {}", s));
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let cond = self.expr(condition);
                self.line(&format!("if {} then", cond));
                self.indent += 1;
                for s in then_branch {
                    self.emit_stmt(s);
                }
                self.indent -= 1;
                if !else_branch.is_empty() {
                    self.line("else");
                    self.indent += 1;
                    for s in else_branch {
                        self.emit_stmt(s);
                    }
                    self.indent -= 1;
                }
                self.line("end");
            }
            Stmt::While {
                condition, body, ..
            } => {
                let cond = self.expr(condition);
                self.line(&format!("while {} do", cond));
                self.indent += 1;
                for s in body {
                    self.emit_stmt(s);
                }
                self.indent -= 1;
                self.line("end");
            }
            Stmt::For {
                var,
                start,
                end,
                step,
                body,
                ..
            } => {
                let s = self.expr(start);
                let e = self.expr(end);
                let header = match step {
                    Some(step) => {
                        let st = self.expr(step);
                        format!("for {} = {}, {}, {} do", var, s, e, st)
                    }
                    None => format!("for {} = {}, {} do", var, s, e),
                };
                self.line(&header);
                self.indent += 1;
                for stmt in body {
                    self.emit_stmt(stmt);
                }
                self.indent -= 1;
                self.line("end");
            }
            Stmt::ForIn {
                vars,
                iterable,
                body,
                ..
            } => {
                let iter = self.expr(iterable);
                self.line(&format!("for {} in {} do", vars.join(", "), iter));
                self.indent += 1;
                for stmt in body {
                    self.emit_stmt(stmt);
                }
                self.indent -= 1;
                self.line("end");
            }
            Stmt::Break => self.line("break"),
            Stmt::Continue => self.line("continue"),
            Stmt::StructField(s) => self.emit_struct(s),
            Stmt::Function(f) => {
                self.emit_function(f, false);
            }
        }
    }

    fn expr(&self, e: &Expr) -> String {
        match e {
            Expr::Number(n) => format_number(*n),
            Expr::String(s) => quote_string(s),
            Expr::Bool(b) => b.to_string(),
            Expr::Nil => "nil".to_string(),
            Expr::Ident(n) => n.clone(),
            Expr::Access {
                target,
                field,
                method,
                ..
            } => {
                let t = self.expr(target);
                if *method {
                    format!("{}:{}", t, field)
                } else {
                    format!("{}.{}", t, field)
                }
            }
            Expr::Index { target, index, .. } => {
                let t = self.expr(target);
                let i = self.expr(index);
                format!("{}[{}]", t, i)
            }
            Expr::Call { callee, args, .. } => {
                // `rblx->event(fn)` becomes `event:Connect(fn)`.
                if let Expr::RblxEvent { path, .. } = callee.as_ref() {
                    let a = args
                        .iter()
                        .map(|a| self.expr(a))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return format!("{}:Connect({})", path, a);
                }
                let c = self.expr(callee);
                let a = args
                    .iter()
                    .map(|a| self.expr(a))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}({})", c, a)
            }
            Expr::Unary { op, expr, .. } => {
                let e = self.expr(expr);
                match op {
                    UnaryOp::Neg => format!("-{}", e),
                    UnaryOp::Not => format!("not {}", e),
                }
            }
            Expr::Binary {
                left, op, right, ..
            } => {
                let l = self.expr(left);
                let r = self.expr(right);
                format!("{} {} {}", l, op.to_luau(), r)
            }
            Expr::Table { entries, .. } => {
                let parts: Vec<String> = entries
                    .iter()
                    .map(|e| match e {
                        TableEntry::Positional(v) => self.expr(v),
                        TableEntry::Named(k, v) => format!("{} = {}", k, self.expr(v)),
                    })
                    .collect();
                format!("{{ {} }}", parts.join(", "))
            }
            Expr::Function { params, body, .. } => {
                let mut out = format!("function({})", self.format_params(params));
                for s in body {
                    let mut sub = Codegen::new();
                    sub.indent = 1;
                    sub.emit_stmt(s);
                    out.push('\n');
                    out.push_str(&sub.output);
                }
                out.push_str("\nend");
                out
            }
            Expr::Rblx { path, .. } => path.clone(),
            Expr::RblxEvent { path, .. } => path.clone(),
            Expr::Range {
                start,
                end,
                inclusive,
                ..
            } => {
                let s = self.expr(start);
                let e = self.expr(end);
                if *inclusive {
                    format!("{{ start = {}, stop = {}, inclusive = true }}", s, e)
                } else {
                    format!("{{ start = {}, stop = {} }}", s, e)
                }
            }
        }
    }
}

/// Format a number the way Luau wants it (drop trailing `.0`).
fn format_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        n.to_string()
    }
}

/// Quote a string as a Luau string literal.
fn quote_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Transpile a single Xlua source string into Luau.
pub fn transpile(src: &str) -> Result<String, crate::parser::ParseError> {
    let program = crate::parser::parse(src)?;
    Ok(Codegen::new().generate(&program))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transpiles_arithmetic() {
        let out = transpile("func add(a, b) {\n    return a + b\n}\n").unwrap();
        assert!(out.contains("local function add(a, b)"));
        assert!(out.contains("return a + b"));
    }

    #[test]
    fn transpiles_logical_to_luau() {
        let out = transpile("let x = a && b || !c\n").unwrap();
        assert!(out.contains("local x = a and b or not c"));
    }

    #[test]
    fn transpiles_rblx_api() {
        let out = transpile("let players = rblx.game.Players\n").unwrap();
        assert!(out.contains("local players = game.Players"));
    }

    #[test]
    fn transpiles_rblx_event() {
        let out = transpile("rblx->part.Touched(func(hit) {\n    print(hit)\n})\n").unwrap();
        assert!(out.contains("part.Touched:Connect(function(hit)"));
    }

    #[test]
    fn transpiles_struct_to_type() {
        let out = transpile("struct Point {\n    x: number\n    y: number\n}\n").unwrap();
        assert!(out.contains("export type Point = { x: number, y: number }"));
    }

    #[test]
    fn transpiles_for_range() {
        let out = transpile("for i in range(1, 10) {\n    print(i)\n}\n").unwrap();
        assert!(out.contains("for i = 1, 10 do"));
    }

    #[test]
    fn transpiles_string() {
        let out = transpile("let s = \"hello\"\n").unwrap();
        assert!(out.contains("local s = \"hello\""));
    }

    #[test]
    fn transpiles_exclusive_range() {
        let out = transpile("for i in 1..5 {\n    print(i)\n}\n").unwrap();
        assert!(out.contains("for i = 1, 5 - 1 do"));
    }

    #[test]
    fn transpiles_inclusive_range() {
        let out = transpile("for i in 1..=5 {\n    print(i)\n}\n").unwrap();
        assert!(out.contains("for i = 1, 5 do"));
    }

    #[test]
    fn transpiles_concat_via_double_plus() {
        let out = transpile("let s = \"a\" ++ \"b\"\n").unwrap();
        assert!(out.contains("local s = \"a\" .. \"b\""));
    }

    #[test]
    fn transpiles_standalone_range() {
        let out = transpile("let r = 0..10\n").unwrap();
        assert!(out.contains("local r = { start = 0, stop = 10 }"));
    }
}
