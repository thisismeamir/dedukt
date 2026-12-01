//! Bidirectional intensional MLTT type & proof checker with assumption tracking.

use crate::ir::{CoreTerm, DeBruijnIdx, ModuleItem, Provenance, TermArena, TermId, UniverseLevel, Usage};
use crate::nbe::{NbeEngine, Neutral, Val, ValId};
use crate::{KernelDiagnostic, KernelErrorCode};
use dedukt_span::Span;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BindingKind { Local, Assumed, Proven(ValId) }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ContextEntry { pub ty: ValId, pub usage: Usage, pub kind: BindingKind, pub uses: u32 }

#[derive(Default, Debug)]
pub struct Context { entries: Vec<ContextEntry>, env: Vec<ValId> }

impl Context {
    pub fn new() -> Self { Self::default() }
    pub fn depth(&self) -> u32 { self.entries.len() as u32 }
    pub fn env(&self) -> &[ValId] { &self.env }
    pub fn push_local(&mut self, ty: ValId, usage: Usage, val: ValId) {
        self.entries.push(ContextEntry { ty, usage, kind: BindingKind::Local, uses: 0 });
        self.env.push(val);
    }
    pub fn push_assumed(&mut self, ty: ValId, nbe: &mut NbeEngine<'_>) -> ValId {
        let val = nbe.push_neutral(Neutral::Assumed(self.depth()));
        self.entries.push(ContextEntry { ty, usage: Usage::Unrestricted, kind: BindingKind::Assumed, uses: 0 });
        self.env.push(val);
        val
    }
    pub fn push_proven(&mut self, ty: ValId, val: ValId) {
        self.entries.push(ContextEntry { ty, usage: Usage::Unrestricted, kind: BindingKind::Proven(val), uses: 0 });
        self.env.push(val);
    }
    pub fn pop_raw(&mut self) { self.entries.pop(); self.env.pop(); }
    pub fn pop_checked(&mut self, sp: Span) -> Result<(), KernelDiagnostic> {
        self.env.pop();
        if let Some(e) = self.entries.pop() {
            if e.usage == Usage::Unique && e.uses != 1 {
                return Err(err(KernelErrorCode::E0302, sp, "unique binding must be used exactly once"));
            }
        }
        Ok(())
    }
    pub fn has_assumptions(&self) -> bool {
        self.entries.iter().any(|e| matches!(e.kind, BindingKind::Assumed))
    }
}

fn err(code: KernelErrorCode, sp: Span, msg: &str) -> KernelDiagnostic {
    KernelDiagnostic::new(code, sp, msg)
}

pub struct TypeChecker<'a> {
    arena: &'a TermArena,
    pub nbe: NbeEngine<'a>,
    erased_mode: bool,
}

impl<'a> TypeChecker<'a> {
    pub fn new(arena: &'a TermArena) -> Self {
        Self { arena, nbe: NbeEngine::new(arena), erased_mode: false }
    }
    pub fn eval(&mut self, ctx: &Context, term: TermId) -> ValId { self.nbe.eval(ctx.env(), term) }
    pub fn infer_sort(&mut self, ctx: &mut Context, term: TermId) -> Result<UniverseLevel, KernelDiagnostic> {
        let prev = self.erased_mode;
        self.erased_mode = true;
        let ty = self.infer(ctx, term);
        self.erased_mode = prev;
        match *self.nbe.val(ty?) {
            Val::Sort(u) => Ok(u),
            _ => Err(err(KernelErrorCode::E0203, self.arena.span(term), "expected a type inhabiting Type_u")),
        }
    }
    pub fn check(&mut self, ctx: &mut Context, term: TermId, expected: ValId) -> Result<(), KernelDiagnostic> {
        let sp = self.arena.span(term);
        match (self.arena.get(term), self.nbe.val(expected).clone()) {
            (CoreTerm::Sort(UniverseLevel(u)), Val::Sort(UniverseLevel(v))) => {
                if u.checked_add(1) == Some(v) { Ok(()) }
                else { Err(err(KernelErrorCode::E0201, sp, "universe level violation (Type : Type forbidden)")) }
            }
            (CoreTerm::Lam { usage, domain, body }, Val::Pi { usage: pu, domain: pd, codomain }) => {
                if usage != pu { return Err(err(KernelErrorCode::E0301, sp, "binder usage mismatch")); }
                self.infer_sort(ctx, domain)?;
                let dv = self.eval(ctx, domain);
                if !self.nbe.conv(ctx.depth(), dv, pd) { return Err(err(KernelErrorCode::E0202, sp, "lambda domain mismatch")); }
                let v = self.nbe.fresh_var(ctx.depth());
                ctx.push_local(dv, usage, v);
                let cod = self.nbe.apply_closure(&codomain, v);
                let res = self.check(ctx, body, cod);
                let pop = ctx.pop_checked(sp);
                res.and(pop)
            }
            _ => {
                let inferred = self.infer(ctx, term)?;
                if self.nbe.conv(ctx.depth(), inferred, expected) { Ok(()) }
                else { Err(err(KernelErrorCode::E0202, sp, "type mismatch: terms are not definitionally equal")) }
            }
        }
    }

    fn infer_binder_sort(&mut self, ctx: &mut Context, usage: Usage, domain: TermId, codomain: TermId) -> Result<ValId, KernelDiagnostic> {
        let i = self.infer_sort(ctx, domain)?;
        let d = self.eval(ctx, domain);
        let v = self.nbe.fresh_var(ctx.depth());
        ctx.push_local(d, usage, v);
        let j = self.infer_sort(ctx, codomain);
        ctx.pop_raw();
        Ok(self.nbe.push_val(Val::Sort(i.max(j?))))
    }
    pub fn infer(&mut self, ctx: &mut Context, term: TermId) -> Result<ValId, KernelDiagnostic> {
        let sp = self.arena.span(term);
        match self.arena.get(term) {
            CoreTerm::Var(DeBruijnIdx(i)) => {
                let idx = ctx.entries.len().checked_sub(1 + i as usize)
                    .ok_or_else(|| err(KernelErrorCode::E0210, sp, "unbound de Bruijn variable"))?;
                let e = &mut ctx.entries[idx];
                if !self.erased_mode {
                    if e.usage == Usage::Erased { return Err(err(KernelErrorCode::E0301, sp, "erased binding used in relevant position")); }
                    e.uses += 1;
                    if e.usage == Usage::Unique && e.uses > 1 { return Err(err(KernelErrorCode::E0302, sp, "unique binding used more than once")); }
                }
                Ok(e.ty)
            }
            CoreTerm::Sym { ty, .. } | CoreTerm::Intrinsic { ty, .. } => { self.infer_sort(ctx, ty)?; Ok(self.eval(ctx, ty)) }
            CoreTerm::Sort(UniverseLevel(u)) => {
                let next = u.checked_add(1).ok_or_else(|| err(KernelErrorCode::E0201, sp, "universe level overflow"))?;
                Ok(self.nbe.push_val(Val::Sort(UniverseLevel(next))))
            }
            CoreTerm::Pi { usage, domain, codomain } => self.infer_binder_sort(ctx, usage, domain, codomain),
            CoreTerm::Sigma { domain, codomain } | CoreTerm::W { domain, codomain } => {
                self.infer_binder_sort(ctx, Usage::Unrestricted, domain, codomain)
            }
            CoreTerm::Lam { .. } => Err(err(KernelErrorCode::E0203, sp, "lambda requires an expected Π-type via check()")),
            CoreTerm::App { func, arg } => {
                let ft = self.infer(ctx, func)?;
                let Val::Pi { usage, domain, codomain } = self.nbe.val(ft).clone() else {
                    return Err(err(KernelErrorCode::E0204, sp, "expected Π-type in application"));
                };
                let prev = self.erased_mode;
                if usage == Usage::Erased { self.erased_mode = true; }
                let chk = self.check(ctx, arg, domain);
                self.erased_mode = prev;
                chk?;
                let av = self.eval(ctx, arg);
                Ok(self.nbe.apply_closure(&codomain, av))
            }
            CoreTerm::Pair { fst, snd, sigma_ty } => {
                self.infer_sort(ctx, sigma_ty)?;
                let st = self.eval(ctx, sigma_ty);
                let Val::Sigma { domain, codomain } = self.nbe.val(st).clone() else {
                    return Err(err(KernelErrorCode::E0205, sp, "expected Σ-type for pair"));
                };
                self.check(ctx, fst, domain)?;
                let fv = self.eval(ctx, fst);
                let snd_ty = self.nbe.apply_closure(&codomain, fv);
                self.check(ctx, snd, snd_ty)?;
                Ok(st)
            }
            CoreTerm::Proj1(p) => match self.nbe.val(self.infer(ctx, p)?).clone() {
                Val::Sigma { domain, .. } => Ok(domain),
                _ => Err(err(KernelErrorCode::E0205, sp, "expected Σ-type in Proj1")),
            },
            CoreTerm::Proj2(p) => {
                let Val::Sigma { codomain, .. } = self.nbe.val(self.infer(ctx, p)?).clone() else {
                    return Err(err(KernelErrorCode::E0205, sp, "expected Σ-type in Proj2"));
                };
                let pv = self.eval(ctx, p);
                let p1 = self.nbe.proj1(pv);
                Ok(self.nbe.apply_closure(&codomain, p1))
            }
            CoreTerm::Id { ty, lhs, rhs } => {
                let i = self.infer_sort(ctx, ty)?;
                let tv = self.eval(ctx, ty);
                self.check(ctx, lhs, tv)?;
                self.check(ctx, rhs, tv)?;
                Ok(self.nbe.push_val(Val::Sort(i)))
            }
            CoreTerm::Refl { ty, term: x } => {
                self.infer_sort(ctx, ty)?;
                let tv = self.eval(ctx, ty);
                self.check(ctx, x, tv)?;
                let xv = self.eval(ctx, x);
                Ok(self.nbe.push_val(Val::Id { ty: tv, lhs: xv, rhs: xv }))
            }
            CoreTerm::J { ty, lhs, motive, base, rhs, proof } => {
                self.infer_sort(ctx, ty)?;
                let tv = self.eval(ctx, ty);
                self.check(ctx, lhs, tv)?;
                self.check(ctx, rhs, tv)?;
                let (lv, rv) = (self.eval(ctx, lhs), self.eval(ctx, rhs));
                let Val::Id { ty: pt_ty, lhs: pl, rhs: pr } = self.nbe.val(self.infer(ctx, proof)?).clone() else {
                    return Err(err(KernelErrorCode::E0206, sp, "expected Id type in J eliminator"));
                };
                let d = ctx.depth();
                if !(self.nbe.conv(d, pt_ty, tv) && self.nbe.conv(d, pl, lv) && self.nbe.conv(d, pr, rv)) {
                    return Err(err(KernelErrorCode::E0202, sp, "J proof endpoints do not match"));
                }
                let mv = self.eval(ctx, motive);
                let refl_l = self.nbe.push_val(Val::Refl { ty: tv, term: lv });
                let ml = self.nbe.apply(mv, lv);
                let base_ty = self.nbe.apply(ml, refl_l);
                self.check(ctx, base, base_ty)?;
                let pv = self.eval(ctx, proof);
                let mr = self.nbe.apply(mv, rv);
                Ok(self.nbe.apply(mr, pv))
            }
            CoreTerm::Empty | CoreTerm::Unit | CoreTerm::Nat => Ok(self.nbe.push_val(Val::Sort(UniverseLevel(0)))),
            CoreTerm::Absurd { motive, proof } => {
                self.infer_sort(ctx, motive)?;
                if !matches!(self.nbe.val(self.infer(ctx, proof)?), Val::Empty) {
                    return Err(err(KernelErrorCode::E0207, sp, "expected Empty (⊥) in Absurd"));
                }
                Ok(self.eval(ctx, motive))
            }
            CoreTerm::Star => Ok(self.nbe.push_val(Val::Unit)),
            CoreTerm::Zero => Ok(self.nbe.push_val(Val::Nat)),
            CoreTerm::Succ(n) => {
                if !matches!(self.nbe.val(self.infer(ctx, n)?), Val::Nat) { return Err(err(KernelErrorCode::E0208, sp, "expected Nat in Succ")); }
                Ok(self.nbe.push_val(Val::Nat))
            }
            CoreTerm::NatElim { motive, base, step: _, target } => {
                if !matches!(self.nbe.val(self.infer(ctx, target)?), Val::Nat) { return Err(err(KernelErrorCode::E0208, sp, "expected Nat in NatElim")); }
                let (mv, z) = (self.eval(ctx, motive), self.nbe.push_val(Val::Zero));
                let base_ty = self.nbe.apply(mv, z);
                self.check(ctx, base, base_ty)?;
                let tv = self.eval(ctx, target);
                Ok(self.nbe.apply(mv, tv))
            }
            CoreTerm::Sup { label, branch: _, w_ty } => {
                self.infer_sort(ctx, w_ty)?;
                let wt = self.eval(ctx, w_ty);
                let Val::W { domain, .. } = self.nbe.val(wt).clone() else { return Err(err(KernelErrorCode::E0209, sp, "expected W-type in Sup")); };
                self.check(ctx, label, domain)?;
                Ok(wt)
            }
            CoreTerm::WElim { motive, step: _, target } => {
                if !matches!(self.nbe.val(self.infer(ctx, target)?), Val::W { .. }) { return Err(err(KernelErrorCode::E0209, sp, "expected W-type in WElim")); }
                let (mv, tv) = (self.eval(ctx, motive), self.eval(ctx, target));
                Ok(self.nbe.apply(mv, tv))
            }
            CoreTerm::Inductive { id, .. } => {
                let decl = self.arena.inductive(id).ok_or_else(|| err(KernelErrorCode::E0210, sp, "unknown inductive"))?;
                Ok(self.nbe.push_val(Val::Sort(decl.level)))
            }
            CoreTerm::Ctor { ind, ctor_idx, .. } => {
                let decl = self.arena.inductive(ind).ok_or_else(|| err(KernelErrorCode::E0210, sp, "unknown inductive"))?;
                let ctor = decl.ctors.get(ctor_idx as usize).ok_or_else(|| err(KernelErrorCode::E0210, sp, "unknown constructor"))?;
                Ok(self.eval(ctx, ctor.ty))
            }
            CoreTerm::Match { target, motive, branches } => {
                let Val::Inductive { id, .. } = *self.nbe.val(self.infer(ctx, target)?) else {
                    return Err(err(KernelErrorCode::E0211, sp, "expected inductive type in Match"));
                };
                let decl = self.arena.inductive(id).ok_or_else(|| err(KernelErrorCode::E0210, sp, "unknown inductive"))?;
                if branches.len as usize != decl.ctors.len() { return Err(err(KernelErrorCode::E0211, sp, "match branch count mismatch")); }
                let (mv, tv) = (self.eval(ctx, motive), self.eval(ctx, target));
                Ok(self.nbe.apply(mv, tv))
            }
            CoreTerm::Quote(t) | CoreTerm::Reflect(t) => self.infer(ctx, t),
        }
    }
    pub fn verify_theorem(
        &mut self, ctx: &mut Context, name: String, ty: TermId, proof: TermId, allow_assumptions: bool,
    ) -> Result<ModuleItem, KernelDiagnostic> {
        let sp = self.arena.span(proof);
        if !allow_assumptions && ctx.has_assumptions() {
            return Err(err(KernelErrorCode::E0212, sp, "cannot export theorem with active local `assume` hypotheses"));
        }
        self.infer_sort(ctx, ty)?;
        let tv = self.eval(ctx, ty);
        self.check(ctx, proof, tv)?;
        let provenance = if ctx.has_assumptions() { Provenance::Assumed } else { Provenance::Proven };
        Ok(ModuleItem { name, ty, body: Some(proof), provenance, span: sp })
    }
}
