use crate::token::{Token, TokenId};
use dedukt_span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxKind {
    File, Expr, Decl, Context, OperatorDecl, OperatorInterp,
    NotationDecl, DefBlock, TheoremDecl, FunDecl, SymbolicDecl, WhenBranch, Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CstChild { Token(TokenId), Node(NodeId) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CstNode { pub id: NodeId, pub kind: SyntaxKind, pub span: Span, pub children: Vec<CstChild> }

#[derive(Debug, Clone, Default)]
pub struct CstArena { pub tokens: Vec<Token>, pub nodes: Vec<CstNode> }

impl CstArena {
    pub fn new(tokens: Vec<Token>) -> Self { Self { tokens, nodes: Vec::new() } }
    pub fn alloc(&mut self, kind: SyntaxKind, span: Span, children: Vec<CstChild>) -> NodeId {
        let id = NodeId(self.nodes.len() as u32);
        self.nodes.push(CstNode { id, kind, span, children });
        id
    }
    pub fn get(&self, id: NodeId) -> &CstNode { &self.nodes[id.0 as usize] }
    pub fn reconstruct(&self, root: NodeId, src: &str) -> String {
        let mut out = String::new();
        self.push_text(root, src, &mut out);
        out
    }
    fn push_text(&self, id: NodeId, src: &str, out: &mut String) {
        for &child in &self.get(id).children {
            match child {
                CstChild::Token(tid) => { let s = self.tokens[tid.0 as usize].span; out.push_str(&src[s.start as usize..s.end as usize]); }
                CstChild::Node(nid) => self.push_text(nid, src, out),
            }
        }
    }
}
