//! JavaScript reference discovery with SWC's parser (AST, not regular expressions).
use splint_types::{RawRef, RefKind};
use std::collections::BTreeMap;
use swc_common::{input::StringInput, BytePos, Spanned};
use swc_ecma_ast::{
    CallExpr, Callee, EsVersion, ExportAll, Expr, ImportDecl, Lit, MetaPropKind, NamedExport,
    NewExpr, Str, Tpl,
};
use swc_ecma_parser::{lexer::Lexer, EsSyntax, Parser, Syntax};
use swc_ecma_visit::{Visit, VisitWith};

struct Hit {
    start: usize,
    end: usize,
    r: RawRef,
}
#[derive(Default)]
struct Finder(Vec<Hit>);

impl Finder {
    fn push(&mut self, s: &Str, kind: RefKind) {
        let span = s.span();
        let raw = s.value.to_string_lossy().into_owned();
        self.0.push(Hit {
            start: span.lo.0 as usize - 1,
            end: span.hi.0 as usize - 1,
            r: RawRef {
                raw,
                kind,
                group: None,
                cors: false,
            },
        });
    }
    /// A template literal without substitutions is a constant.
    fn template(&mut self, t: &Tpl, kind: RefKind) {
        if let ([], [only]) = (t.exprs.as_slice(), t.quasis.as_slice()) {
            let span = t.span();
            let raw = only.raw.to_string();
            self.0.push(Hit {
                start: span.lo.0 as usize - 1,
                end: span.hi.0 as usize - 1,
                r: RawRef {
                    raw,
                    kind,
                    group: None,
                    cors: false,
                },
            });
        }
    }
    fn first_string(&mut self, args: &[swc_ecma_ast::ExprOrSpread], index: usize, kind: RefKind) {
        match args.get(index).map(|a| &*a.expr) {
            Some(Expr::Lit(Lit::Str(s))) => self.push(s, kind),
            Some(Expr::Tpl(t)) => self.template(t, kind),
            _ => {}
        }
    }
}

impl Visit for Finder {
    fn visit_import_decl(&mut self, n: &ImportDecl) {
        self.push(&n.src, RefKind::Module);
    }
    fn visit_export_all(&mut self, n: &ExportAll) {
        self.push(&n.src, RefKind::Module);
    }
    fn visit_named_export(&mut self, n: &NamedExport) {
        if let Some(src) = &n.src {
            self.push(src, RefKind::Module);
        }
    }
    fn visit_call_expr(&mut self, n: &CallExpr) {
        match &n.callee {
            Callee::Import(_) => self.first_string(&n.args, 0, RefKind::Module),
            Callee::Expr(e) => match &**e {
                Expr::Ident(i) if &*i.sym == "fetch" => {
                    self.first_string(&n.args, 0, RefKind::Data)
                }
                Expr::Member(m)
                    if m.prop.as_ident().is_some_and(|p| &*p.sym == "fetch")
                        && m.obj.as_ident().is_some_and(|o| {
                            matches!(&*o.sym, "window" | "self" | "globalThis")
                        }) =>
                {
                    self.first_string(&n.args, 0, RefKind::Data);
                }
                // XMLHttpRequest#open(method, url)
                Expr::Member(m)
                    if m.prop.as_ident().is_some_and(|p| &*p.sym == "open")
                        && n.args.len() >= 2 =>
                {
                    if let Some(Expr::Lit(Lit::Str(method))) = n.args.first().map(|a| &*a.expr) {
                        if matches!(&*method.value.to_string_lossy(), "GET" | "POST") {
                            self.first_string(&n.args, 1, RefKind::Data);
                        }
                    }
                }
                _ => {}
            },
            Callee::Super(_) => {}
        }
        n.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &NewExpr) {
        if let (Expr::Ident(i), Some(args)) = (&*n.callee, &n.args) {
            if &*i.sym == "Worker" {
                self.first_string(args, 0, RefKind::Module);
            }
        }
        n.visit_children_with(self);
    }
}

fn hits(js: &str) -> Result<Vec<Hit>, String> {
    if too_deep(js) {
        return Err("nested too deeply to check".into());
    }
    // Byte positions are 1-based so that 0 stays SWC's dummy position.
    let end = BytePos(u32::try_from(js.len() + 1).map_err(|_| "script too large")?);
    let lexer = Lexer::new(
        Syntax::Es(EsSyntax::default()),
        EsVersion::latest(),
        StringInput::new(js, BytePos(1), end),
        None,
    );
    let mut parser = Parser::new_from(lexer);
    let program = parser
        .parse_program()
        .map_err(|e| format!("{:?}", e.kind()))?;
    let mut finder = Finder::default();
    program.visit_with(&mut finder);
    finder.0.sort_by_key(|h| h.start);
    Ok(finder.0)
}

/// SWC recurses per nesting level, so refuse input that could exhaust the stack.
fn too_deep(js: &str) -> bool {
    let mut depth = 0usize;
    js.bytes().any(|b| {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth > 400
    })
}

#[derive(Default)]
struct ModuleOnly(bool);

impl Visit for ModuleOnly {
    fn visit_expr(&mut self, n: &Expr) {
        match n {
            // In a classic script `await` parses as a name, so it marks top-level await.
            Expr::Ident(i) if &*i.sym == "await" => self.0 = true,
            Expr::MetaProp(m) if m.kind == MetaPropKind::ImportMeta => self.0 = true,
            Expr::Call(c) if matches!(c.callee, Callee::Import(_)) => self.0 = true,
            _ => {}
        }
        n.visit_children_with(self);
    }
}

/// The wrapper keeps what a module guarantees: its own scope and strict mode.
pub fn wrap_classic(js: &str) -> String {
    format!("(function () {{\n\"use strict\";\n{js}\n}})();\n")
}

fn parses_as_module(js: &str) -> bool {
    let Ok(end) = u32::try_from(js.len() + 1) else {
        return false;
    };
    let lexer = Lexer::new(
        Syntax::Es(EsSyntax::default()),
        EsVersion::latest(),
        StringInput::new(js, BytePos(1), BytePos(end)),
        None,
    );
    let mut parser = Parser::new_from(lexer);
    parser.parse_module().is_ok() && parser.take_errors().is_empty()
}

/// Whether a module uses nothing that only a module can: no imports, exports,
/// `import.meta` or top-level `await`. Such a file behaves the same as a classic script.
pub fn self_contained(js: &str) -> bool {
    // The file must be a valid module by itself, or wrapping it could change its structure.
    if too_deep(js) || !parses_as_module(js) {
        return false;
    }
    let wrapped = wrap_classic(js);
    let Ok(end) = u32::try_from(wrapped.len() + 1) else {
        return false;
    };
    let lexer = Lexer::new(
        Syntax::Es(EsSyntax::default()),
        EsVersion::latest(),
        StringInput::new(&wrapped, BytePos(1), BytePos(end)),
        None,
    );
    let mut parser = Parser::new_from(lexer);
    let Ok(script) = parser.parse_script() else {
        return false;
    };
    if !parser.take_errors().is_empty() {
        return false;
    }
    let mut found = ModuleOnly::default();
    script.visit_with(&mut found);
    !found.0
}

/// `Err` means the script does not parse; callers surface it instead of guessing.
pub fn scan(js: &str) -> Result<Vec<RawRef>, String> {
    Ok(hits(js)?.into_iter().map(|h| h.r).collect())
}

pub fn rewrite(js: &str, changes: &BTreeMap<String, Option<String>>) -> Result<String, String> {
    let mut out = js.to_owned();
    for h in hits(js)?.into_iter().rev() {
        if let Some(change) = changes.get(&h.r.raw) {
            let new = change.as_deref().unwrap_or("data:,");
            let quoted = format!(
                "'{}'",
                new.replace('\\', "\\\\")
                    .replace('\'', "\\'")
                    .replace('<', "\\x3c")
            );
            out.replace_range(h.start..h.end, &quoted);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const JS: &str = "import a from './a.js';\n// fetch('no')\nfetch('data/x.json'); import('./b.js'); new Worker('w.js'); x.open('GET','y.json'); const s = \"fetch('no2')\";";
    #[test]
    fn finds_only_calls() {
        let r = scan(JS).unwrap();
        assert_eq!(
            r.iter().map(|r| r.raw.as_str()).collect::<Vec<_>>(),
            ["./a.js", "data/x.json", "./b.js", "w.js", "y.json"]
        );
    }
    #[test]
    fn only_self_contained_modules_can_become_classic_scripts() {
        for ok in [
            "const a = 1; document.title = a;",
            "async function f() { await fetch('x') } f(); // end",
        ] {
            assert!(self_contained(ok), "{ok}");
        }
        for no in [
            "import a from './a.js'",
            "export const a = 1",
            "console.log(import.meta.url)",
            "await fetch('x')",
            "import('./b.js')",
            "return 1 }) (); (function () {",
            "with (a) {}",
            "function (",
        ] {
            assert!(!self_contained(no), "accepted: {no}");
        }
    }
    #[test]
    fn rewrites_and_reports_parse_errors() {
        let out = rewrite(
            "const é = fetch(\"X.json\")",
            &BTreeMap::from([("X.json".into(), Some("x.json".into()))]),
        )
        .unwrap();
        assert_eq!(out, "const é = fetch('x.json')");
        assert!(scan("function (").is_err());
        assert!(scan(&"[".repeat(200_000)).is_err());
        assert_eq!(scan("window.fetch(`a.json`)").unwrap()[0].raw, "a.json");
    }
}
