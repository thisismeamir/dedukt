use crate::ast::{AstArena, DeclId, DeclKind, DefItem, ExprId};
use crate::cst::{CstArena, CstChild, NodeId, SyntaxKind};
use crate::expr::ExprParser;
use crate::lexer::lex;
use crate::token::{Token, TokenId, TokenKind};
use dedukt_span::{Diagnostic, FileId, Span};

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub cst: CstArena, pub root: NodeId, pub ast: AstArena,
    pub items: Vec<DeclId>, pub diagnostics: Vec<Diagnostic>,
}

/// Parses a DeduKt v0.1 source file into a lossless CST + arena-backed Surface AST.
pub fn parse(file: FileId, src: &str) -> ParseResult {
    let lx = lex(file, src);
    let mut cst = CstArena::new(lx.tokens);
    let children = cst.tokens.iter().filter(|t| t.kind != TokenKind::Eof).map(|t| CstChild::Token(t.id)).collect();
    let root = cst.alloc(SyntaxKind::File, Span::new(file, 0, src.len() as u32), children);
    let (mut ast, mut diagnostics) = (AstArena::default(), lx.diagnostics);
    let mut p = Parser { file, src, tokens: &cst.tokens, idx: 0, ast: &mut ast, diagnostics: &mut diagnostics };
    let mut items = Vec::new();
    while p.cur().kind != TokenKind::Eof { items.push(p.parse_decl()); }
    ParseResult { cst, root, ast, items, diagnostics }
}

pub(crate) struct Parser<'a> {
    pub(crate) file: FileId, pub(crate) src: &'a str, pub(crate) tokens: &'a [Token],
    pub(crate) idx: usize, pub(crate) ast: &'a mut AstArena, pub(crate) diagnostics: &'a mut Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    pub(crate) fn skip_trivia(&mut self) { while self.idx < self.tokens.len() && self.tokens[self.idx].kind.is_trivia() { self.idx += 1; } }
    pub(crate) fn cur(&mut self) -> Token { self.skip_trivia(); self.tokens[self.idx.min(self.tokens.len() - 1)] }
    pub(crate) fn peek_non_trivia(&self, n: usize) -> Token {
        self.tokens[self.idx..].iter().filter(|t| !t.kind.is_trivia()).nth(n).copied().unwrap_or(*self.tokens.last().unwrap())
    }
    pub(crate) fn bump(&mut self) -> Token { let t = self.cur(); if t.kind != TokenKind::Eof { self.idx += 1; } t }
    pub(crate) fn eat(&mut self, k: TokenKind) -> bool { if self.cur().kind == k { self.bump(); true } else { false } }
    pub(crate) fn text(&self, t: Token) -> &'a str { &self.src[t.span.start as usize..t.span.end as usize] }
    pub(crate) fn join(&self, a: Span, b: Span) -> Span { Span::new(self.file, a.start, b.end) }
    pub(crate) fn expect_semi(&mut self) -> Span {
        let t = self.cur();
        if t.kind == TokenKind::Semi { self.bump().span } else {
            self.diagnostics.push(Diagnostic::error("E0125", "expected mandatory ';' terminator", t.span));
            t.span
        }
    }
    pub(crate) fn parse_expr(&mut self) -> ExprId {
        let mut ep = ExprParser { file: self.file, src: self.src, tokens: self.tokens, idx: self.idx, ast: self.ast, diagnostics: self.diagnostics };
        let id = ep.parse_expr(0);
        self.idx = ep.idx;
        id
    }

    pub(crate) fn parse_decl(&mut self) -> DeclId {
        let start = self.cur().span;
        let mut anns = Vec::new();
        while self.cur().kind == TokenKind::Annotation {
            let ann = self.bump();
            if self.text(ann) == "@context" { return self.parse_context(anns, start); }
            anns.push(ann.id);
        }
        match self.cur().kind {
            TokenKind::KwUniverse => { self.bump(); let name = self.bump().id; let end = self.expect_semi(); self.ast.alloc_decl(anns, DeclKind::Universe { name }, self.join(start, end)) }
            TokenKind::KwAssume => { self.bump(); let prop = self.parse_expr(); let end = self.expect_semi(); self.ast.alloc_decl(anns, DeclKind::Assume { prop }, self.join(start, end)) }
            TokenKind::KwProperty => { self.bump(); let name = self.bump().id; let (items, end) = self.parse_decl_braces(); self.ast.alloc_decl(anns, DeclKind::Property { name, items }, self.join(start, end)) }
            TokenKind::KwOperator => self.parse_operator_decl(anns, start),
            TokenKind::KwBinary => self.parse_binary_interp(anns, start),
            TokenKind::KwNotation => self.parse_notation(anns, start),
            TokenKind::KwTheorem => self.parse_theorem(anns, start),
            TokenKind::KwFun => self.parse_fun(anns, false, start),
            TokenKind::KwAlgorithm | TokenKind::KwStrategy | TokenKind::KwTransform => self.parse_symbolic(anns, start),
            TokenKind::Ident if self.peek_non_trivia(1).kind == TokenKind::LBrace => {
                let name = self.bump().id; let (items, end) = self.parse_def_items();
                self.ast.alloc_decl(anns, DeclKind::DefBlock { name, items }, self.join(start, end))
            }
            TokenKind::Ident if self.peek_non_trivia(1).kind == TokenKind::Eq => {
                let name = self.bump().id; self.bump(); let value = self.parse_expr(); let end = self.expect_semi();
                let sp = self.join(start, end);
                self.ast.alloc_decl(anns, DeclKind::DefBlock { name, items: vec![DefItem::Return { label: None, ty: None, value, span: sp }] }, sp)
            }
            _ => { let e = self.parse_expr(); let end = self.expect_semi(); self.ast.alloc_decl(anns, DeclKind::ExprDecl(e), self.join(start, end)) }
        }
    }

    fn parse_context(&mut self, anns: Vec<TokenId>, start: Span) -> DeclId {
        let name = self.bump().id;
        let extends = self.eat(TokenKind::KwExtends).then(|| self.bump().id);
        let (items, end) = self.parse_decl_braces();
        self.ast.alloc_decl(anns, DeclKind::Context { name, extends, items }, self.join(start, end))
    }

    fn parse_operator_decl(&mut self, anns: Vec<TokenId>, start: Span) -> DeclId {
        self.bump();
        if self.cur().kind == TokenKind::KwFun { return self.parse_fun(anns, true, start); }
        self.eat(TokenKind::KwBinary);
        let symbol = self.bump().id;
        let end = self.expect_semi();
        self.ast.alloc_decl(anns, DeclKind::OperatorBinary { symbol }, self.join(start, end))
    }

    fn parse_binary_interp(&mut self, anns: Vec<TokenId>, start: Span) -> DeclId {
        self.bump(); let name = self.bump().id;
        let (mut operator, mut domain, mut properties) = (None, None, Vec::new());
        self.eat(TokenKind::LBrace);
        while !matches!(self.cur().kind, TokenKind::RBrace | TokenKind::Eof) {
            match self.cur().kind {
                TokenKind::KwOperator => { self.bump(); self.eat(TokenKind::Colon); operator = Some(self.bump().id); self.expect_semi(); }
                TokenKind::KwDomain => { self.bump(); self.eat(TokenKind::Colon); domain = Some(self.parse_expr()); self.expect_semi(); }
                TokenKind::KwProperties => {
                    self.bump(); self.eat(TokenKind::LBrace);
                    while !matches!(self.cur().kind, TokenKind::RBrace | TokenKind::Eof) { properties.push(self.bump().id); self.expect_semi(); }
                    self.eat(TokenKind::RBrace);
                }
                _ => { self.bump(); }
            }
        }
        let end = self.bump_or_cur(TokenKind::RBrace);
        self.ast.alloc_decl(anns, DeclKind::BinaryInterp { name, operator, domain, properties }, self.join(start, end))
    }

    fn parse_notation(&mut self, anns: Vec<TokenId>, start: Span) -> DeclId {
        self.bump(); let name = self.bump().id;
        let mut rules = Vec::new();
        self.eat(TokenKind::LBrace);
        while !matches!(self.cur().kind, TokenKind::RBrace | TokenKind::Eof) {
            let mut params = Vec::new();
            while !matches!(self.cur().kind, TokenKind::Arrow | TokenKind::RBrace | TokenKind::Eof) {
                params.push(self.parse_expr()); self.eat(TokenKind::Comma);
            }
            self.eat(TokenKind::Arrow);
            let tpl = self.bump().id;
            self.expect_semi();
            rules.push((params, tpl));
        }
        let end = self.bump_or_cur(TokenKind::RBrace);
        self.ast.alloc_decl(anns, DeclKind::Notation { name, rules }, self.join(start, end))
    }

    fn parse_theorem(&mut self, anns: Vec<TokenId>, start: Span) -> DeclId {
        self.bump(); let name = self.bump().id;
        let mut params = Vec::new();
        while self.cur().kind == TokenKind::LParen { params.push(self.parse_expr()); }
        self.eat(TokenKind::Colon);
        let ret_ty = self.parse_expr();
        let (body, end) = self.parse_def_items();
        self.ast.alloc_decl(anns, DeclKind::Theorem { name, params, ret_ty, body }, self.join(start, end))
    }

    fn parse_fun(&mut self, anns: Vec<TokenId>, is_operator: bool, start: Span) -> DeclId {
        self.bump(); let name = self.bump().id;
        self.eat(TokenKind::Colon);
        let sig = self.parse_expr();
        let (body, end) = self.parse_def_items();
        self.ast.alloc_decl(anns, DeclKind::Fun { is_operator, name, sig, body }, self.join(start, end))
    }

    fn parse_symbolic(&mut self, anns: Vec<TokenId>, start: Span) -> DeclId {
        let kind = self.bump().id; let name = self.bump().id;
        let mut params = Vec::new();
        while self.cur().kind == TokenKind::LParen { params.push(self.parse_expr()); }
        let (body, end) = self.parse_def_items();
        self.ast.alloc_decl(anns, DeclKind::Symbolic { kind, name, params, body }, self.join(start, end))
    }

    fn parse_decl_braces(&mut self) -> (Vec<DeclId>, Span) {
        let mut items = Vec::new();
        self.eat(TokenKind::LBrace);
        while !matches!(self.cur().kind, TokenKind::RBrace | TokenKind::Eof) { items.push(self.parse_decl()); }
        (items, self.bump_or_cur(TokenKind::RBrace))
    }

    fn parse_return(&mut self) -> DefItem {
        let tok = self.bump();
        let label = (tok.kind == TokenKind::ReturnLabel).then_some(tok.id);
        let ty = if self.eat(TokenKind::Colon) { let t = self.parse_expr(); self.eat(TokenKind::Eq); Some(t) } else { None };
        let value = self.parse_expr();
        let end = self.expect_semi();
        DefItem::Return { label, ty, value, span: self.join(tok.span, end) }
    }

    fn parse_def_items(&mut self) -> (Vec<DefItem>, Span) {
        let mut items = Vec::new();
        self.eat(TokenKind::LBrace);
        while !matches!(self.cur().kind, TokenKind::RBrace | TokenKind::Eof) {
            let st = self.cur();
            match st.kind {
                TokenKind::KwReturn | TokenKind::ReturnLabel => items.push(self.parse_return()),
                TokenKind::KwWhen => {
                    self.bump(); self.eat(TokenKind::LBrace);
                    let mut branches = Vec::new();
                    while !matches!(self.cur().kind, TokenKind::RBrace | TokenKind::Eof) {
                        let cond = self.parse_expr(); self.eat(TokenKind::Arrow);
                        let body = if self.cur().kind == TokenKind::LBrace { self.parse_def_items().0 }
                            else if matches!(self.cur().kind, TokenKind::KwReturn | TokenKind::ReturnLabel) { vec![self.parse_return()] }
                            else { vec![DefItem::LocalDecl(self.parse_decl())] };
                        branches.push((cond, body));
                    }
                    let end = self.bump_or_cur(TokenKind::RBrace);
                    self.eat(TokenKind::Semi);
                    items.push(DefItem::When { branches, span: self.join(st.span, end) });
                }
                TokenKind::KwProof => { self.bump(); items.extend(self.parse_def_items().0); }
                _ => items.push(DefItem::LocalDecl(self.parse_decl())),
            }
        }
        (items, self.bump_or_cur(TokenKind::RBrace))
    }

    fn bump_or_cur(&mut self, k: TokenKind) -> Span {
        let t = self.cur();
        if k == TokenKind::RBrace && crate::recovery::check_rbrace(t, self.diagnostics).is_none() { return t.span; }
        if t.kind == k { self.bump().span } else { t.span }
    }
}
