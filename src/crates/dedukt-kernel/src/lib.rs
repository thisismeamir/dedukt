#![forbid(unsafe_code)]

//! DeduKt TCB: intensional MLTT Core IR, NbE conversion, and proof checker.
//! Spec v0.1 (§2.1, §3.1–3.4, §17–18) & ADR-0002. Zero `unsafe`, `std` + `dedukt-span` only.

pub mod check;
pub mod ir;
pub mod nbe;

use dedukt_span::Span;

pub use check::{BindingKind, Context, ContextEntry, TypeChecker};
pub use ir::{
    CoreTerm, CtorDecl, DeBruijnIdx, InductiveDecl, InductiveId, IntrinsicId, ModuleItem,
    Provenance, SymId, TermArena, TermId, TermSlice, UniverseLevel, Usage, VerifiedModule,
};
pub use nbe::{Closure, NbeEngine, NeutId, Neutral, Val, ValId};

/// Structured kernel diagnostic codes (CONTRIBUTING §4, ADR-0002 §5).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum KernelErrorCode {
    E0201, // Universe cycle or invalid universe level (e.g. Type : Type)
    E0202, // Type mismatch or definitional conversion failure (A ≢ B)
    E0203, // Expected a type inhabiting a universe Type_u
    E0204, // Expected a Π-type in function application
    E0205, // Expected a Σ-type in projection
    E0206, // Expected an Identity type Id(A, x, y) in J eliminator
    E0207, // Expected Empty (⊥) in Absurd eliminator
    E0208, // Expected Nat in Succ or NatElim
    E0209, // Expected W-type in Sup or WElim
    E0210, // Unbound de Bruijn variable or unknown inductive/constructor
    E0211, // Invalid inductive Match branch count or motive mismatch
    E0212, // Attempt to export local `assume` hypothesis as proven theorem
    E0301, // Erased binding used in computationally relevant position
    E0302, // Unique linear binding used more than once or dropped illegally
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDiagnostic {
    pub code: KernelErrorCode,
    pub span: Span,
    pub message: String,
}

impl KernelDiagnostic {
    pub fn new(code: KernelErrorCode, span: Span, message: impl Into<String>) -> Self {
        Self { code, span, message: message.into() }
    }
}
