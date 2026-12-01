use crate::ast::DeclKind;
use crate::parser::ParseResult;
use crate::token::{Token, TokenKind};
use dedukt_span::{Diagnostic, Span};
use std::fmt::Write;

/// Returns `true` if `kind` safely anchors top-level declaration recovery.
pub fn is_decl_sync(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Semi | TokenKind::RBrace | TokenKind::Annotation
            | TokenKind::KwUniverse | TokenKind::KwAssume | TokenKind::KwProperty
            | TokenKind::KwOperator | TokenKind::KwBinary | TokenKind::KwNotation
            | TokenKind::KwTheorem | TokenKind::KwFun | TokenKind::KwAlgorithm
            | TokenKind::KwStrategy | TokenKind::Eof
    )
}

/// Validates a closing `}` delimiter, emitting `E0126` if unclosed.
pub fn check_rbrace(cur: Token, diagnostics: &mut Vec<Diagnostic>) -> Option<Span> {
    if cur.kind == TokenKind::RBrace {
        Some(cur.span)
    } else {
        diagnostics.push(Diagnostic::error("E0126", "expected closing '}' for block", cur.span));
        None
    }
}

/// Serializes a `ParseResult` into a deterministic YAML snapshot (YAML-only policy).
pub fn to_yaml_snapshot(res: &ParseResult, src: &str) -> String {
    let mut out = String::new();
    let roundtrip = res.cst.reconstruct(res.root, src) == src;
    let _ = writeln!(out, "roundtrip_lossless: {roundtrip}");
    let _ = writeln!(out, "items:");
    for &id in &res.items {
        let d = res.ast.decl(id);
        let tag = match &d.kind {
            DeclKind::Universe { .. } => "universe",
            DeclKind::Assume { .. } => "assume",
            DeclKind::Property { .. } => "property",
            DeclKind::OperatorBinary { .. } => "operator_binary",
            DeclKind::BinaryInterp { .. } => "binary_interp",
            DeclKind::Notation { .. } => "notation",
            DeclKind::Context { .. } => "context",
            DeclKind::DefBlock { .. } => "def_block",
            DeclKind::Theorem { .. } => "theorem",
            DeclKind::Fun { .. } => "fun",
            DeclKind::Symbolic { .. } => "symbolic",
            DeclKind::ExprDecl(_) => "expr_decl",
            DeclKind::Error => "error",
        };
        let _ = writeln!(out, "  - kind: {tag}\n    span: [{}, {}]", d.span.start, d.span.end);
    }
    let _ = writeln!(out, "diagnostics:");
    for diag in &res.diagnostics {
        let _ = writeln!(out, "  - code: \"{}\"\n    span: [{}, {}]", diag.code, diag.span.start, diag.span.end);
    }
    out
}
