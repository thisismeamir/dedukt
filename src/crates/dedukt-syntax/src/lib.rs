//! DeduKt v0.1 Frontend Syntax Crate (`dedukt-syntax`).
//!
//! Provides the lossless lexer, token stream, arena-backed CST, Surface AST,
//! Pratt expression parser, declaration/context/notation/definition-block
//! parser, and synchronization-based error recovery (`E0101`–`E0199`).

pub mod lexer;
pub mod token;

pub use lexer::{lex, LexResult};
pub use token::{Token, TokenId, TokenKind};
