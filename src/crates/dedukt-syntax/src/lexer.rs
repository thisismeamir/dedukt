use crate::token::{Token, TokenId, TokenKind};
use dedukt_span::{Diagnostic, FileId, Span};

/// Output of the lossless lexer: full token stream (including trivia) + diagnostics.
#[derive(Debug, Clone)]
pub struct LexResult {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lexes `src` into a lossless token stream with `E0101`–`E0119` diagnostics.
pub fn lex(file: FileId, src: &str) -> LexResult {
    let mut lx = Lexer { file, src, pos: 0, tokens: Vec::new(), diagnostics: Vec::new() };
    lx.run();
    LexResult { tokens: lx.tokens, diagnostics: lx.diagnostics }
}

struct Lexer<'a> {
    file: FileId,
    src: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<char> { self.src[self.pos..].chars().next() }
    fn peek_at(&self, off: usize) -> Option<char> { self.src[self.pos..].chars().nth(off) }
    fn starts_comment(&self) -> bool { matches!((self.peek(), self.peek_at(1)), (Some('/'), Some('/' | '*'))) }
    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }
    fn span(&self, start: usize, end: usize) -> Span { Span::new(self.file, start as u32, end as u32) }
    fn emit(&mut self, kind: TokenKind, start: usize) {
        let id = TokenId(self.tokens.len() as u32);
        self.tokens.push(Token { id, kind, span: self.span(start, self.pos) });
    }
    fn err(&mut self, code: &'static str, msg: &'static str, start: usize) {
        self.diagnostics.push(Diagnostic::error(code, msg, self.span(start, self.pos)));
        self.emit(TokenKind::Error, start);
    }

    fn run(&mut self) {
        while let Some(ch) = self.peek() {
            let start = self.pos;
            match ch {
                ' ' | '\t' => { while matches!(self.peek(), Some(' ' | '\t')) { self.bump(); } self.emit(TokenKind::Whitespace, start); }
                '\r' | '\n' => { if ch == '\r' { self.bump(); } if self.peek() == Some('\n') { self.bump(); } self.emit(TokenKind::Newline, start); }
                '/' if self.peek_at(1) == Some('/') => self.lex_line_comment(start),
                '/' if self.peek_at(1) == Some('*') => self.lex_block_comment(start),
                '"' => self.lex_delimited(start, '"', TokenKind::StringLit, "E0101", "unterminated string literal"),
                '`' => self.lex_delimited(start, '`', TokenKind::BacktickTemplate, "E0103", "unterminated notation template"),
                '@' => self.lex_annotation(start),
                c if c.is_ascii_digit() => self.lex_number(start),
                c if is_ident_start(c) => self.lex_ident_or_label(start),
                '(' | ')' | '{' | '}' | '[' | ']' | ';' | ',' | '.' | '!' | '→' | '≡' => {
                    self.bump();
                    let k = match ch {
                        '(' => TokenKind::LParen, ')' => TokenKind::RParen, '{' => TokenKind::LBrace,
                        '}' => TokenKind::RBrace, '[' => TokenKind::LBracket, ']' => TokenKind::RBracket,
                        ';' => TokenKind::Semi, ',' => TokenKind::Comma, '.' => TokenKind::Dot,
                        '!' => TokenKind::Bang, '→' => TokenKind::Arrow, _ => TokenKind::DefEq,
                    };
                    self.emit(k, start);
                }
                ':' => {
                    self.bump();
                    let k = match self.peek() {
                        Some(':') => { self.bump(); TokenKind::ColonColon }
                        Some('>') => { self.bump(); TokenKind::Supertype }
                        _ => TokenKind::Colon,
                    };
                    self.emit(k, start);
                }
                '<' if self.peek_at(1) == Some(':') => { self.bump(); self.bump(); self.emit(TokenKind::Subtype, start); }
                '-' if self.peek_at(1) == Some('>') => { self.bump(); self.bump(); self.emit(TokenKind::Arrow, start); }
                '=' if self.peek_at(1) == Some('>') => { self.bump(); self.bump(); self.emit(TokenKind::FatArrow, start); }
                '=' if !self.peek_at(1).is_some_and(is_op_char) => { self.bump(); self.emit(TokenKind::Eq, start); }
                c if is_op_char(c) => self.lex_operator(start),
                _ => { self.bump(); self.err("E0105", "unexpected character", start); }
            }
        }
        self.emit(TokenKind::Eof, self.pos);
    }

    fn lex_line_comment(&mut self, start: usize) {
        let is_doc = self.src[start..].starts_with("///");
        while !matches!(self.peek(), None | Some('\n' | '\r')) { self.bump(); }
        self.emit(if is_doc { TokenKind::DocComment } else { TokenKind::LineComment }, start);
    }

    fn lex_block_comment(&mut self, start: usize) {
        self.bump(); self.bump();
        let mut depth = 1u32;
        while depth > 0 {
            match (self.peek(), self.peek_at(1)) {
                (Some('/'), Some('*')) => { self.bump(); self.bump(); depth += 1; }
                (Some('*'), Some('/')) => { self.bump(); self.bump(); depth -= 1; }
                (Some(_), _) => { self.bump(); }
                (None, _) => return self.err("E0102", "unterminated block comment", start),
            }
        }
        self.emit(TokenKind::BlockComment, start);
    }

    fn lex_delimited(&mut self, start: usize, quote: char, kind: TokenKind, code: &'static str, msg: &'static str) {
        self.bump();
        while let Some(c) = self.peek() {
            if c == '\\' && quote == '"' { self.bump(); self.bump(); continue; }
            self.bump();
            if c == quote { return self.emit(kind, start); }
        }
        self.err(code, msg, start);
    }

    fn lex_annotation(&mut self, start: usize) {
        self.bump();
        if !self.peek().is_some_and(is_ident_start) { return self.err("E0104", "expected identifier after '@'", start); }
        while self.peek().is_some_and(is_ident_continue) { self.bump(); }
        self.emit(TokenKind::Annotation, start);
    }

    fn lex_number(&mut self, start: usize) {
        while matches!(self.peek(), Some('0'..='9' | '_')) { self.bump(); }
        if self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            while matches!(self.peek(), Some('0'..='9' | '_')) { self.bump(); }
            self.emit(TokenKind::FloatLit, start);
        } else {
            self.emit(TokenKind::IntLit, start);
        }
    }

    fn lex_ident_or_label(&mut self, start: usize) {
        while self.peek().is_some_and(is_ident_continue) { self.bump(); }
        let slice = &self.src[start..self.pos];
        if slice == "_" { return self.emit(TokenKind::Underscore, start); }
        if slice == "return" && self.peek() == Some('@') {
            self.bump();
            if !self.peek().is_some_and(is_ident_start) { return self.err("E0106", "expected label after 'return@'", start); }
            while self.peek().is_some_and(is_ident_continue) { self.bump(); }
            return self.emit(TokenKind::ReturnLabel, start);
        }
        self.emit(TokenKind::from_keyword(slice), start);
    }

    fn lex_operator(&mut self, start: usize) {
        while self.peek().is_some_and(is_op_char) && !self.starts_comment() { self.bump(); }
        if self.peek() == Some('_') {
            self.bump();
            match self.peek() {
                Some(c) if is_ident_start(c) => {
                    while self.peek().is_some_and(is_ident_continue) { self.bump(); }
                    while self.peek() == Some('.') && self.peek_at(1).is_some_and(is_ident_start) {
                        self.bump();
                        while self.peek().is_some_and(is_ident_continue) { self.bump(); }
                    }
                    self.emit(TokenKind::QualifiedOp, start);
                }
                Some(c) if c.is_ascii_digit() => {
                    while self.peek().is_some_and(char::is_alphanumeric) { self.bump(); }
                    self.err("E0111", "operator qualifier must start with an identifier character", start);
                }
                _ => self.err("E0110", "missing operator qualifier after '_'", start),
            }
        } else {
            self.emit(TokenKind::OpSymbol, start);
        }
    }
}

fn is_ident_start(c: char) -> bool { c.is_alphabetic() || c == '_' }
fn is_ident_continue(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn is_op_char(c: char) -> bool { matches!(c, '+' | '-' | '*' | '/' | '^' | '%' | '<' | '>' | '&' | '|' | '~' | '⊗' | '∘' | '⋆' | '⊕') }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_v01_constructs_and_preserves_roundtrip() {
        let src = "universe Type0;\nnotation Integral { a : Bound -> `\\int_a^b x`; }\n\
                   result { return@name : String = \"t\"; return A +_LinearAlgebra.Tensorial B; }\n";
        let res = lex(FileId(0), src);
        assert!(res.diagnostics.is_empty());
        let rebuilt: String = res.tokens.iter().filter(|t| t.kind != TokenKind::Eof)
            .map(|t| &src[t.span.start as usize..t.span.end as usize]).collect();
        assert_eq!(rebuilt, src);
        assert!(res.tokens.iter().any(|t| t.kind == TokenKind::KwUniverse));
        assert!(res.tokens.iter().any(|t| t.kind == TokenKind::BacktickTemplate));
        assert!(res.tokens.iter().any(|t| t.kind == TokenKind::ReturnLabel));
        assert!(res.tokens.iter().any(|t| t.kind == TokenKind::QualifiedOp));
    }

    #[test]
    fn reports_lexical_errors() {
        for (src, code) in [
            ("\"unterminated", "E0101"), ("/* unclosed", "E0102"), ("`unclosed", "E0103"),
            ("@ 123", "E0104"), ("A +_ B", "E0110"), ("A +_123 B", "E0111"),
        ] {
            let res = lex(FileId(0), src);
            assert!(res.diagnostics.iter().any(|d| d.code == code), "expected {code} for {src}");
        }
    }
}
