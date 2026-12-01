use dedukt_span::Span;

/// Arena index handle for a token in the lossless token stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenId(pub u32);

/// DeduKt v0.1 lexical token kinds (Spec v0.1 + Lead Co-Design).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    // Core & MLTT keywords
    KwUniverse, KwTheorem, KwProof, KwRefl, KwAssume, KwProperty, KwFun,
    KwReturn, KwWhen, KwIf, KwElse, KwWhere,
    // Context & notation keywords
    KwOperator, KwBinary, KwNotation, KwDomain, KwProperties,
    KwContext, KwContains, KwExtends,
    // Symbolic & strategy keywords
    KwAlgorithm, KwStrategy, KwTransform, KwMatch, KwRewrite, KwIn,
    KwTry, KwRepeat, KwMatches,
    // Identifiers, annotations, labels, and operators
    Ident, Annotation, ReturnLabel, OpSymbol, QualifiedOp,
    // Literals & notation templates
    IntLit, FloatLit, StringLit, BacktickTemplate,
    // Structural punctuation
    Colon, ColonColon, Bang, Subtype, Supertype, Arrow, FatArrow,
    Eq, DefEq, Semi, Comma, Dot, Underscore,
    LParen, RParen, LBrace, RBrace, LBracket, RBracket,
    // Lossless trivia & control
    Whitespace, Newline, LineComment, BlockComment, DocComment, Eof, Error,
}

impl TokenKind {
    pub fn is_trivia(self) -> bool {
        matches!(self, Self::Whitespace | Self::Newline | Self::LineComment | Self::BlockComment | Self::DocComment)
    }

    pub fn from_keyword(s: &str) -> Self {
        match s {
            "universe" => Self::KwUniverse, "theorem" => Self::KwTheorem, "proof" => Self::KwProof,
            "refl" => Self::KwRefl, "assume" => Self::KwAssume, "property" => Self::KwProperty,
            "fun" => Self::KwFun, "return" => Self::KwReturn, "when" => Self::KwWhen,
            "if" => Self::KwIf, "else" => Self::KwElse, "where" => Self::KwWhere,
            "operator" => Self::KwOperator, "binary" => Self::KwBinary, "notation" => Self::KwNotation,
            "domain" => Self::KwDomain, "properties" => Self::KwProperties, "context" => Self::KwContext,
            "contains" => Self::KwContains, "extends" => Self::KwExtends, "algorithm" => Self::KwAlgorithm,
            "strategy" => Self::KwStrategy, "transform" => Self::KwTransform, "match" => Self::KwMatch,
            "rewrite" => Self::KwRewrite, "in" => Self::KwIn, "try" => Self::KwTry,
            "repeat" => Self::KwRepeat, "matches" => Self::KwMatches, _ => Self::Ident,
        }
    }
}

/// A single token in the lossless token stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub id: TokenId,
    pub kind: TokenKind,
    pub span: Span,
}
