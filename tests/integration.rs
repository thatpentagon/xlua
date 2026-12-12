//! End-to-end tests using the public library API.

use xlua::compiler::{compile_source, CompileOptions};

#[test]
fn end_to_end_program() {
    let src = r#"
import utils

struct Vec2 {
    x: number
    y: number
}

func add(a: number, b: number) -> number {
    return a + b
}

func main() {
    let v = Vec2 { x = 1, y = 2 }
    let ok = v.x > 0 && v.y < 10
    if ok {
        print(add(v.x, v.y))
    }
    for i in range(1, 4) {
        print(i)
    }
    rblx->workspace.Touched(func(p) {
        print(p)
    })
}
"#;
    let out = compile_source(src, &CompileOptions::default()).unwrap();

    assert!(out.contains("local utils = require(\"utils\")"));
    assert!(out.contains("export type Vec2 = { x: number, y: number }"));
    assert!(out.contains("local function add(a: number, b: number): number"));
    assert!(out.contains("if ok then"));
    assert!(out.contains("for i = 1, 4 do"));
    assert!(out.contains("workspace.Touched:Connect(function(p)"));
}

#[test]
fn inline_imports_mode() {
    let opts = CompileOptions {
        inline_imports: true,
        ..Default::default()
    };
    let src = "import x\nlet a = 1\n";
    // With inline imports and no resolvable file, it should error (not emit require).
    let result = compile_source(src, &opts);
    assert!(result.is_err());
}

#[test]
fn logical_operators_map_to_luau() {
    let out = compile_source("let r = a && b || !c\n", &CompileOptions::default()).unwrap();
    assert!(out.contains("local r = a and b or not c"));
}
