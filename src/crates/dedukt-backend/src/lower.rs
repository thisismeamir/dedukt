//! Meaning-preserving lowering from kernel `VerifiedModule` to `LirModule`.
//! Enforces Spec §2.3 (trust wall), §3.4 (explicit-only erasure), §12.2–12.4, §13.

use crate::diagnostics::{
    BackendDiagnostic, E_APPROX_TO_EXACT_COERCION, E_CONFLICTING_NUMERIC_ANNOTATIONS,
    E_NON_UNIQUE_INPLACE_MUTATION, E_OPEN_SYMBOL_IN_CLOSED_EXEC, E_UNKNOWN_LOWER_INTRINSIC,
    E_UNKNOWN_REQUIRED_ANNOTATION, E_UNVERIFIED_ASSUMPTION_IN_CLOSED_EXEC,
};
use crate::intrinsics::IntrinsicRegistry;
use crate::ir::{
    ExecAnnotation, IntrinsicId, LirArena, LirExpr, LirFunc, LirId, LirModule, NumericBackend,
    PrecisionSpec, Span,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TermId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage { Erased, Unique, Unrestricted }

#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationAttr { pub name: String, pub required: bool, pub span: Span }

#[derive(Debug, Clone, PartialEq)]
pub enum CoreTerm {
    Var(u32),
    Sym(SymId),
    UnitVal,
    NatLit(u64),
    ApproxLit { value: f64, error_bound: Option<f64> },
    Lam { usage: Usage, body: TermId },
    App { func: TermId, arg: TermId, arg_usage: Usage },
    Ctor { tag: u32, args: Vec<TermId> },
    Match { target: TermId, branches: Vec<(u32, TermId)> },
    NatAdd(TermId, TermId),
    NatSub(TermId, TermId),
    Intrinsic { id: IntrinsicId, args: Vec<TermId>, target_usage: Usage },
    Assumption { name: String },
}

#[derive(Debug, Default, Clone)]
pub struct CoreArena { terms: Vec<CoreTerm>, spans: Vec<Span> }

impl CoreArena {
    pub fn alloc(&mut self, term: CoreTerm, span: Span) -> TermId {
        let id = TermId(self.terms.len() as u32);
        self.terms.push(term);
        self.spans.push(span);
        id
    }
    pub fn term(&self, id: TermId) -> &CoreTerm { &self.terms[id.0 as usize] }
    pub fn span(&self, id: TermId) -> Span { self.spans[id.0 as usize] }
}

#[derive(Debug, Clone)]
pub struct VerifiedDef {
    pub name: String,
    pub annotations: Vec<AnnotationAttr>,
    pub params: Vec<Usage>,
    pub body: TermId,
    pub span: Span,
}

/// Kernel-certified module boundary (Contract B -> D).
#[derive(Debug, Default, Clone)]
pub struct VerifiedModule { pub arena: CoreArena, pub defs: Vec<VerifiedDef> }

pub fn lower_verified_module(
    module: &VerifiedModule,
    registry: &IntrinsicRegistry,
) -> Result<LirModule, BackendDiagnostic> {
    let mut out = LirModule::default();
    for def in &module.defs {
        let annotations = validate_annotations(&def.annotations)?;
        let exact_only = annotations.contains(&ExecAnnotation::Exact);
        // Spec §3.4: strip ONLY explicitly marked `Usage::Erased` parameters.
        let mut slot_map = Vec::with_capacity(def.params.len());
        let (mut live_params, mut erased_params) = (0u16, 0u16);
        for usage in &def.params {
            if *usage == Usage::Erased {
                slot_map.push(None);
                erased_params += 1;
            } else {
                slot_map.push(Some(live_params as u32));
                live_params += 1;
            }
        }
        let body = lower_term(&module.arena, def.body, &slot_map, exact_only, registry, &mut out.arena)?;
        out.functions.push(LirFunc {
            name: def.name.clone(), annotations, params: live_params, erased_params, body, span: def.span,
        });
    }
    Ok(out)
}

fn validate_annotations(attrs: &[AnnotationAttr]) -> Result<Vec<ExecAnnotation>, BackendDiagnostic> {
    let mut parsed = Vec::with_capacity(attrs.len());
    for attr in attrs {
        match ExecAnnotation::from_name(&attr.name) {
            Some(tag) => parsed.push(tag),
            None if attr.required => {
                return Err(BackendDiagnostic::new(
                    E_UNKNOWN_REQUIRED_ANNOTATION, attr.span,
                    format!("unknown required execution annotation '{}'", attr.name),
                ));
            }
            None => {}
        }
    }
    if parsed.contains(&ExecAnnotation::Exact) && parsed.contains(&ExecAnnotation::Approximate) {
        return Err(BackendDiagnostic::new(
            E_CONFLICTING_NUMERIC_ANNOTATIONS, attrs[0].span,
            "cannot combine @exact and @approximate on the same definition",
        ));
    }
    Ok(parsed)
}

fn lower_term(
    core: &CoreArena, id: TermId, slots: &[Option<u32>], exact_only: bool,
    reg: &IntrinsicRegistry, lir: &mut LirArena,
) -> Result<LirId, BackendDiagnostic> {
    let span = core.span(id);
    let expr = match core.term(id) {
        CoreTerm::UnitVal => LirExpr::Unit,
        CoreTerm::NatLit(n) => LirExpr::NatLit(*n),
        CoreTerm::ApproxLit { value, error_bound } => {
            if exact_only {
                return Err(BackendDiagnostic::new(
                    E_APPROX_TO_EXACT_COERCION, span, "Approx literal forbidden inside @exact definition",
                ));
            }
            LirExpr::ApproxF64 {
                value: *value, precision: PrecisionSpec::Binary64,
                error_bound: *error_bound, backend: NumericBackend::Stage0VmF64,
            }
        }
        CoreTerm::Sym(sym) => {
            return Err(BackendDiagnostic::new(
                E_OPEN_SYMBOL_IN_CLOSED_EXEC, span,
                format!("unresolved open symbol Sym({}) rejected in closed VM mode", sym.0),
            ));
        }
        CoreTerm::Assumption { name } => {
            return Err(BackendDiagnostic::new(
                E_UNVERIFIED_ASSUMPTION_IN_CLOSED_EXEC, span,
                format!("unverified assumption '{}' rejected in closed VM mode", name),
            ));
        }
        CoreTerm::Var(idx) => slots.get(*idx as usize).copied().flatten().map_or(LirExpr::Unit, LirExpr::Local),
        CoreTerm::Lam { usage, body } => {
            let mut next = slots.to_vec();
            if *usage == Usage::Erased {
                next.push(None);
                return lower_term(core, *body, &next, exact_only, reg, lir);
            }
            let slot = next.iter().flatten().count() as u32;
            next.push(Some(slot));
            LirExpr::Lam { param_count: 1, body: lower_term(core, *body, &next, exact_only, reg, lir)? }
        }
        CoreTerm::App { func, arg, arg_usage } => {
            let f = lower_term(core, *func, slots, exact_only, reg, lir)?;
            if *arg_usage == Usage::Erased { return Ok(f); }
            LirExpr::App { func: f, args: vec![lower_term(core, *arg, slots, exact_only, reg, lir)?] }
        }
        CoreTerm::Ctor { tag, args } => {
            let mut fields = Vec::with_capacity(args.len());
            for &a in args { fields.push(lower_term(core, a, slots, exact_only, reg, lir)?); }
            LirExpr::Ctor { tag: *tag, fields }
        }
        CoreTerm::Match { target, branches } => {
            let scrut = lower_term(core, *target, slots, exact_only, reg, lir)?;
            let mut arms = Vec::with_capacity(branches.len());
            for &(tag, rhs) in branches { arms.push((tag, lower_term(core, rhs, slots, exact_only, reg, lir)?)); }
            LirExpr::Match { scrutinee: scrut, branches: arms }
        }
        CoreTerm::NatAdd(a, b) => LirExpr::NatAdd(
            lower_term(core, *a, slots, exact_only, reg, lir)?,
            lower_term(core, *b, slots, exact_only, reg, lir)?,
        ),
        CoreTerm::NatSub(a, b) => LirExpr::NatSub(
            lower_term(core, *a, slots, exact_only, reg, lir)?,
            lower_term(core, *b, slots, exact_only, reg, lir)?,
        ),
        CoreTerm::Intrinsic { id: iid, args, target_usage } => {
            let spec = reg.lookup_id(*iid).ok_or_else(|| {
                BackendDiagnostic::new(E_UNKNOWN_LOWER_INTRINSIC, span, format!("unknown @lower intrinsic ID {}", iid.0))
            })?;
            if exact_only && spec.approx_result {
                return Err(BackendDiagnostic::new(
                    E_APPROX_TO_EXACT_COERCION, span,
                    format!("@lower intrinsic '{}' produces Approx value in @exact context", spec.name),
                ));
            }
            let mut la = Vec::with_capacity(args.len());
            for &a in args { la.push(lower_term(core, a, slots, exact_only, reg, lir)?); }
            match spec.name {
                "array_set_inplace" => {
                    if *target_usage != Usage::Unique {
                        return Err(BackendDiagnostic::new(
                            E_NON_UNIQUE_INPLACE_MUTATION, span, "array_set_inplace requires Usage::Unique",
                        ));
                    }
                    LirExpr::UniqueSetInPlace { buf: la[0], index: la[1], value: la[2] }
                }
                "array_alloc" => LirExpr::UniqueAlloc { len: la[0], init: la[1] },
                _ => LirExpr::IntrinsicCall { id: *iid, args: la },
            }
        }
    };
    Ok(lir.alloc_expr(expr, span))
}
