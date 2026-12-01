//! DeduKt v0.1 Frontend Syntax Crate (`dedukt-syntax`).

pub mod ast;
pub mod cst;
pub mod expr;
pub mod lexer;
pub mod parser;
pub mod token;

pub use ast::{AstArena, Decl, DeclId, DeclKind, DefItem, Expr, ExprId, ExprKind, RelKind};
pub use cst::{CstArena, CstChild, CstNode, NodeId, SyntaxKind};
pub use lexer::{lex, LexResult};
pub use parser::{parse, ParseResult};
pub use token::{Token, TokenId, TokenKind};
