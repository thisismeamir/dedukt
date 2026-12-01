use crate::ast::{AstArena, ExprId, ExprKind, RelKind};
use crate::token::{Token, TokenKind};
use dedukt_span::{Diagnostic, FileId, Span};

/// Pratt expression parser separating syntactic associativity from math laws (Spec §8.3).
pub struct ExprParser<'a> {
    pub file: FileId,
    pub src: &'a str,
    pub tokens: &'a [Token],
    pub idx: usize,
    pub ast: &'a mut AstArena,
    pub diagnostics: &'a mut Vec<Diagnostic>,
}

impl<'a> ExprParser<'a> {
    pub fn skip_trivia(&mut self) { while self.idx < self.tokens.len() && self.tokens[self.idx].kind.is_trivia() { self.idx += 1; } }
    pub fn cur(&mut self) -> Token { self.skip_trivia(); self.tokens[self.idx.min(self.tokens.len() - 1)] }
    pub fn bump(&mut self) -> Token { let t = self.cur(); if t.kind != TokenKind::Eof { self.idx += 1; } t }
    fn text(&self, t: Token) -> &'a str { &self.src[t.span.start as usize..t.span.end as usize] }
    fn join(&self, a: Span, b: Span) -> Span { Span::new(self.file, a.start, b.end) }

    pub fn parse_expr(&mut self, min_bp: u8) -> ExprId {
        let mut lhs = self.parse_prefix();
        loop {
            let t = self.cur();
            if t.kind == TokenKind::Dot {
                self.bump();
                let f = self.cur();
                if f.kind == TokenKind::Ident {
                    self.bump();
                    let sp = self.join(self.ast.expr(lhs).span, f.span);
                    lhs = self.ast.alloc_expr(ExprKind::Field { base: lhs, field: f.id }, sp);
                    continue;
                }
                self.diagnostics.push(Diagnostic::error("E0122", "expected field identifier after '.'", f.span));
                break;
            }
            if t.kind == TokenKind::LParen && min_bp <= 100 {
                lhs = self.parse_call(lhs);
                continue;
            }
            if t.kind == TokenKind::Ident && min_bp <= 90 {
                let arg = self.parse_expr(91);
                let sp = self.join(self.ast.expr(lhs).span, self.ast.expr(arg).span);
                lhs = self.ast.alloc_expr(ExprKind::JuxtaApp { callee: lhs, arg }, sp);
                continue;
            }
            if t.kind == TokenKind::ColonColon && min_bp <= 20 {
                self.bump();
                let mut props = vec![self.parse_expr(21)];
                while self.cur().kind == TokenKind::Comma { self.bump(); props.push(self.parse_expr(21)); }
                let end = self.ast.expr(*props.last().unwrap()).span;
                let sp = self.join(self.ast.expr(lhs).span, end);
                lhs = self.ast.alloc_expr(ExprKind::PropConstraint { target: lhs, props }, sp);
                continue;
            }
            let Some((l_bp, r_bp)) = self.infix_bp(t) else { break };
            if l_bp < min_bp { break; }
            self.bump();
            let rhs = self.parse_expr(r_bp);
            let sp = self.join(self.ast.expr(lhs).span, self.ast.expr(rhs).span);
            let kind = match t.kind {
                TokenKind::Arrow => ExprKind::Arrow { lhs, rhs },
                TokenKind::Colon => ExprKind::Relation { lhs, kind: RelKind::TypeOf, rhs },
                TokenKind::Subtype => ExprKind::Relation { lhs, kind: RelKind::Subtype, rhs },
                TokenKind::Supertype => ExprKind::Relation { lhs, kind: RelKind::Supertype, rhs },
                TokenKind::Eq => ExprKind::Relation { lhs, kind: RelKind::PropositionalEq, rhs },
                TokenKind::DefEq => ExprKind::Relation { lhs, kind: RelKind::DefEq, rhs },
                _ => ExprKind::Binary { lhs, op: t.id, rhs },
            };
            lhs = self.ast.alloc_expr(kind, sp);
        }
        lhs
    }

    fn parse_prefix(&mut self) -> ExprId {
        let t = self.cur();
        match t.kind {
            TokenKind::IntLit => { self.bump(); self.ast.alloc_expr(ExprKind::Int(t.id), t.span) }
            TokenKind::FloatLit => { self.bump(); self.ast.alloc_expr(ExprKind::Float(t.id), t.span) }
            TokenKind::StringLit => { self.bump(); self.ast.alloc_expr(ExprKind::Str(t.id), t.span) }
            TokenKind::BacktickTemplate => { self.bump(); self.ast.alloc_expr(ExprKind::Template(t.id), t.span) }
            TokenKind::Ident => { self.bump(); self.ast.alloc_expr(ExprKind::Ident(t.id), t.span) }
            TokenKind::KwRefl => { self.bump(); self.ast.alloc_expr(ExprKind::Refl, t.span) }
            TokenKind::Bang | TokenKind::OpSymbol => {
                self.bump();
                let rhs = self.parse_expr(80);
                let sp = self.join(t.span, self.ast.expr(rhs).span);
                self.ast.alloc_expr(ExprKind::Prefix { op: t.id, rhs }, sp)
            }
            TokenKind::KwContext => {
                self.bump();
                if self.cur().kind == TokenKind::KwContains { self.bump(); }
                let ty = self.parse_expr(41);
                let sp = self.join(t.span, self.ast.expr(ty).span);
                self.ast.alloc_expr(ExprKind::ContextContains(ty), sp)
            }
            TokenKind::KwRewrite => {
                self.bump();
                let proof = self.parse_expr(20);
                if self.cur().kind == TokenKind::KwIn { self.bump(); }
                let target = self.parse_expr(15);
                let sp = self.join(t.span, self.ast.expr(target).span);
                self.ast.alloc_expr(ExprKind::Rewrite { proof, target }, sp)
            }
            TokenKind::LParen => {
                self.bump();
                let inner = if matches!(self.cur().kind, TokenKind::OpSymbol | TokenKind::QualifiedOp) {
                    let op = self.bump();
                    self.ast.alloc_expr(ExprKind::OpRef(op.id), op.span)
                } else {
                    self.parse_expr(0)
                };
                let end = if self.cur().kind == TokenKind::RParen { self.bump().span } else {
                    self.diagnostics.push(Diagnostic::error("E0121", "expected ')'", self.cur().span));
                    self.ast.expr(inner).span
                };
                self.ast.alloc_expr(ExprKind::Paren(inner), self.join(t.span, end))
            }
            _ => {
                self.diagnostics.push(Diagnostic::error("E0120", "expected expression", t.span));
                self.bump();
                self.ast.alloc_expr(ExprKind::Error, t.span)
            }
        }
    }

    fn parse_call(&mut self, callee: ExprId) -> ExprId {
        self.bump();
        let mut args = Vec::new();
        while !matches!(self.cur().kind, TokenKind::RParen | TokenKind::Eof) {
            args.push(self.parse_expr(0));
            if self.cur().kind == TokenKind::Comma { self.bump(); } else { break; }
        }
        let end = if self.cur().kind == TokenKind::RParen { self.bump().span } else {
            self.diagnostics.push(Diagnostic::error("E0121", "expected ')' after arguments", self.cur().span));
            self.cur().span
        };
        let sp = self.join(self.ast.expr(callee).span, end);
        self.ast.alloc_expr(ExprKind::Call { callee, args }, sp)
    }

    fn infix_bp(&self, t: Token) -> Option<(u8, u8)> {
        match t.kind {
            TokenKind::Arrow => Some((10, 10)),
            TokenKind::Colon | TokenKind::Subtype | TokenKind::Supertype => Some((20, 21)),
            TokenKind::Eq | TokenKind::DefEq => Some((30, 31)),
            TokenKind::OpSymbol | TokenKind::QualifiedOp => Some(match self.text(t).split('_').next().unwrap_or("") {
                "+" | "-" => (50, 51), "*" | "/" => (60, 61), "^" => (70, 70), _ => (55, 56),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    #[test]
    fn parses_qualified_ops_chained_fields_and_constraints() {
        for src in [
            "(A +_LinearAlgebra.Tensorial B) +_Tensorial C",
            "a.real", "Expr Tensor", "x : Operator :: !Commutative, Associative",
            "context contains Type0", "rewrite TensorialAssociativity in e",
        ] {
            let lx = lex(FileId(0), src);
            let (mut ast, mut diags) = (AstArena::default(), Vec::new());
            let mut p = ExprParser { file: FileId(0), src, tokens: &lx.tokens, idx: 0, ast: &mut ast, diagnostics: &mut diags };
            let _ = p.parse_expr(0);
            assert!(diags.is_empty(), "unexpected diagnostics for {src}: {diags:?}");
        }
    }
}
