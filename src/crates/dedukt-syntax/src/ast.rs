use crate::token::TokenId;
use dedukt_span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelKind { TypeOf, Subtype, Supertype, PropositionalEq, DefEq }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expr { pub id: ExprId, pub kind: ExprKind, pub span: Span }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprKind {
    Int(TokenId), Float(TokenId), Str(TokenId), Template(TokenId), Ident(TokenId), Refl, OpRef(TokenId),
    Prefix { op: TokenId, rhs: ExprId },
    Binary { lhs: ExprId, op: TokenId, rhs: ExprId },
    Arrow { lhs: ExprId, rhs: ExprId },
    Relation { lhs: ExprId, kind: RelKind, rhs: ExprId },
    PropConstraint { target: ExprId, props: Vec<ExprId> },
    JuxtaApp { callee: ExprId, arg: ExprId },
    Call { callee: ExprId, args: Vec<ExprId> },
    Field { base: ExprId, field: TokenId },
    ContextContains(ExprId),
    Rewrite { proof: ExprId, target: ExprId },
    Paren(ExprId),
    Error,
}

#[derive(Debug, Clone, Default)]
pub struct AstArena { pub exprs: Vec<Expr> }

impl AstArena {
    pub fn alloc_expr(&mut self, kind: ExprKind, span: Span) -> ExprId {
        let id = ExprId(self.exprs.len() as u32);
        self.exprs.push(Expr { id, kind, span });
        id
    }
    pub fn expr(&self, id: ExprId) -> &Expr { &self.exprs[id.0 as usize] }
}
