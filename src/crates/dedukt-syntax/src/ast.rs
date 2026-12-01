use crate::token::TokenId;
use dedukt_span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeclId(pub u32);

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefItem {
    Return { label: Option<TokenId>, ty: Option<ExprId>, value: ExprId, span: Span },
    When { branches: Vec<(ExprId, Vec<DefItem>)>, span: Span },
    If { cond: ExprId, then_body: Vec<DefItem>, else_body: Vec<DefItem>, span: Span },
    LocalDecl(DeclId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decl { pub id: DeclId, pub annotations: Vec<TokenId>, pub kind: DeclKind, pub span: Span }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclKind {
    Universe { name: TokenId },
    Assume { prop: ExprId },
    Property { name: TokenId, items: Vec<DeclId> },
    OperatorBinary { symbol: TokenId },
    BinaryInterp { name: TokenId, operator: Option<TokenId>, domain: Option<ExprId>, properties: Vec<TokenId> },
    Notation { name: TokenId, rules: Vec<(Vec<ExprId>, TokenId)> },
    Context { name: TokenId, extends: Option<TokenId>, items: Vec<DeclId> },
    DefBlock { name: TokenId, items: Vec<DefItem> },
    Theorem { name: TokenId, params: Vec<ExprId>, ret_ty: ExprId, body: Vec<DefItem> },
    Fun { is_operator: bool, name: TokenId, sig: ExprId, body: Vec<DefItem> },
    Symbolic { kind: TokenId, name: TokenId, params: Vec<ExprId>, body: Vec<DefItem> },
    ExprDecl(ExprId),
    Error,
}

#[derive(Debug, Clone, Default)]
pub struct AstArena { pub exprs: Vec<Expr>, pub decls: Vec<Decl> }

impl AstArena {
    pub fn alloc_expr(&mut self, kind: ExprKind, span: Span) -> ExprId {
        let id = ExprId(self.exprs.len() as u32);
        self.exprs.push(Expr { id, kind, span });
        id
    }
    pub fn expr(&self, id: ExprId) -> &Expr { &self.exprs[id.0 as usize] }
    pub fn alloc_decl(&mut self, annotations: Vec<TokenId>, kind: DeclKind, span: Span) -> DeclId {
        let id = DeclId(self.decls.len() as u32);
        self.decls.push(Decl { id, annotations, kind, span });
        id
    }
    pub fn decl(&self, id: DeclId) -> &Decl { &self.decls[id.0 as usize] }
}
