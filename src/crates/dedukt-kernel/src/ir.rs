//! Intensional MLTT Core IR and flat index-based arena allocator (ADR-0002).

use dedukt_span::Span;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TermId(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SymId(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeBruijnIdx(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct IntrinsicId(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UniverseLevel(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct InductiveId(pub u32);

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TermSlice {
    pub start: u32,
    pub len: u32,
}

/// Explicit quantity metadata for Contract B -> D (never enables proof irrelevance).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Usage {
    Erased,
    Unique,
    Unrestricted,
}

/// Complete intensional Martin-Löf Type Theory Core IR (Spec §3.1–3.4, ADR-0002).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CoreTerm {
    Var(DeBruijnIdx),
    Sym { id: SymId, ty: TermId },
    Sort(UniverseLevel),
    Pi { usage: Usage, domain: TermId, codomain: TermId },
    Lam { usage: Usage, domain: TermId, body: TermId },
    App { func: TermId, arg: TermId },
    Sigma { domain: TermId, codomain: TermId },
    Pair { fst: TermId, snd: TermId, sigma_ty: TermId },
    Proj1(TermId),
    Proj2(TermId),
    Id { ty: TermId, lhs: TermId, rhs: TermId },
    Refl { ty: TermId, term: TermId },
    J { ty: TermId, lhs: TermId, motive: TermId, base: TermId, rhs: TermId, proof: TermId },
    Empty,
    Absurd { motive: TermId, proof: TermId },
    Unit,
    Star,
    Nat,
    Zero,
    Succ(TermId),
    NatElim { motive: TermId, base: TermId, step: TermId, target: TermId },
    W { domain: TermId, codomain: TermId },
    Sup { label: TermId, branch: TermId, w_ty: TermId },
    WElim { motive: TermId, step: TermId, target: TermId },
    Inductive { id: InductiveId, args: TermSlice },
    Ctor { ind: InductiveId, ctor_idx: u16, args: TermSlice },
    Match { target: TermId, motive: TermId, branches: TermSlice },
    Quote(TermId),
    Reflect(TermId),
    Intrinsic { id: IntrinsicId, ty: TermId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CtorDecl {
    pub name: String,
    pub ty: TermId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InductiveDecl {
    pub name: String,
    pub level: UniverseLevel,
    pub param_count: u16,
    pub index_count: u16,
    pub ctors: Vec<CtorDecl>,
}

/// Flat index-based arena storing all Core IR nodes without recursive heap pointers.
#[derive(Default, Debug)]
pub struct TermArena {
    terms: Vec<CoreTerm>,
    spans: Vec<Span>,
    arg_pool: Vec<TermId>,
    inductives: Vec<InductiveDecl>,
}

impl TermArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, term: CoreTerm, span: Span) -> TermId {
        let id = TermId(self.terms.len() as u32);
        self.terms.push(term);
        self.spans.push(span);
        id
    }

    pub fn alloc_slice(&mut self, items: &[TermId]) -> TermSlice {
        let start = self.arg_pool.len() as u32;
        self.arg_pool.extend_from_slice(items);
        TermSlice { start, len: items.len() as u32 }
    }

    pub fn get(&self, id: TermId) -> CoreTerm {
        self.terms[id.0 as usize]
    }

    pub fn span(&self, id: TermId) -> Span {
        self.spans[id.0 as usize]
    }

    pub fn slice(&self, s: TermSlice) -> &[TermId] {
        let start = s.start as usize;
        &self.arg_pool[start..start + s.len as usize]
    }

    pub fn register_inductive(&mut self, decl: InductiveDecl) -> InductiveId {
        let id = InductiveId(self.inductives.len() as u32);
        self.inductives.push(decl);
        id
    }

    pub fn inductive(&self, id: InductiveId) -> Option<&InductiveDecl> {
        self.inductives.get(id.0 as usize)
    }

    pub fn len(&self) -> usize {
        self.terms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }
}

/// Distinguishes verified definitions from local `assume` hypotheses (Spec §3.3, §4.5).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Provenance {
    Proven,
    Assumed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleItem {
    pub name: String,
    pub ty: TermId,
    pub body: Option<TermId>,
    pub provenance: Provenance,
    pub span: Span,
}

/// Contract B -> D: kernel-certified module keeping assumptions separate from proofs.
#[derive(Default, Debug)]
pub struct VerifiedModule {
    pub definitions: Vec<ModuleItem>,
    pub assumptions: Vec<ModuleItem>,
}

impl VerifiedModule {
    pub fn push_item(&mut self, item: ModuleItem) {
        match item.provenance {
            Provenance::Proven => self.definitions.push(item),
            Provenance::Assumed => self.assumptions.push(item),
        }
    }

    pub fn is_assumption_free(&self) -> bool {
        self.assumptions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dedukt_span::FileId;

    fn sp() -> Span {
        Span::new(FileId(0), 0, 0)
    }

    #[test]
    fn arena_alloc_and_slice_roundtrip() {
        let mut arena = TermArena::new();
        let nat = arena.alloc(CoreTerm::Nat, sp());
        let z = arena.alloc(CoreTerm::Zero, sp());
        let args = arena.alloc_slice(&[nat, z]);
        assert_eq!(arena.len(), 2);
        assert_eq!(arena.get(nat), CoreTerm::Nat);
        assert_eq!(arena.slice(args), &[nat, z]);
    }

    #[test]
    fn verified_module_separates_assumptions_from_proofs() {
        let mut arena = TermArena::new();
        let nat = arena.alloc(CoreTerm::Nat, sp());
        let z = arena.alloc(CoreTerm::Zero, sp());
        let mut module = VerifiedModule::default();
        module.push_item(ModuleItem {
            name: "h_pos".into(),
            ty: nat,
            body: None,
            provenance: Provenance::Assumed,
            span: sp(),
        });
        module.push_item(ModuleItem {
            name: "zero_def".into(),
            ty: nat,
            body: Some(z),
            provenance: Provenance::Proven,
            span: sp(),
        });
        assert_eq!(module.definitions.len(), 1);
        assert_eq!(module.assumptions.len(), 1);
        assert!(!module.is_assumption_free());
    }
}
