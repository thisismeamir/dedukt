//! Normalization by Evaluation (NbE) and intensional definitional equality (A ≡ B).
//! No proof irrelevance, no equality reflection; open `Sym` and `Assumed` remain neutral.

use crate::ir::{
    CoreTerm, DeBruijnIdx, InductiveId, IntrinsicId, SymId, TermArena, TermId, UniverseLevel, Usage,
};
use dedukt_span::Span;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ValId(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct NeutId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closure { pub env: Vec<ValId>, pub body: TermId }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Neutral {
    Var(u32), Sym { id: SymId, ty: TermId }, Assumed(u32),
    App(NeutId, ValId), Proj1(NeutId), Proj2(NeutId),
    J { lhs: ValId, base: ValId, rhs: ValId, proof: NeutId },
    Absurd { motive: ValId, proof: NeutId },
    NatElim { motive: ValId, base: ValId, step: ValId, target: NeutId },
    WElim { motive: ValId, step: ValId, target: NeutId },
    Match { target: NeutId, motive: ValId, branches: Vec<ValId> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Val {
    Neutral(NeutId), Sort(UniverseLevel),
    Pi { usage: Usage, domain: ValId, codomain: Closure },
    Lam { usage: Usage, domain: ValId, body: Closure },
    Sigma { domain: ValId, codomain: Closure }, Pair { fst: ValId, snd: ValId },
    Id { ty: ValId, lhs: ValId, rhs: ValId }, Refl { ty: ValId, term: ValId },
    Empty, Unit, Star, Nat, Zero, Succ(ValId),
    W { domain: ValId, codomain: Closure }, Sup { label: ValId, branch: ValId },
    WRec { motive: ValId, step: ValId, branch: ValId },
    Inductive { id: InductiveId, args: Vec<ValId> },
    Ctor { ind: InductiveId, ctor_idx: u16, args: Vec<ValId> },
    Quote(TermId), Reflect(ValId), Intrinsic { id: IntrinsicId, ty: ValId },
}

pub struct NbeEngine<'a> {
    arena: &'a TermArena,
    vals: Vec<Val>,
    neutrals: Vec<Neutral>,
}

impl<'a> NbeEngine<'a> {
    pub fn new(arena: &'a TermArena) -> Self {
        Self { arena, vals: Vec::new(), neutrals: Vec::new() }
    }

    pub fn push_val(&mut self, val: Val) -> ValId {
        let id = ValId(self.vals.len() as u32);
        self.vals.push(val);
        id
    }

    pub fn push_neutral(&mut self, neut: Neutral) -> ValId {
        let nid = NeutId(self.neutrals.len() as u32);
        self.neutrals.push(neut);
        self.push_val(Val::Neutral(nid))
    }

    pub fn val(&self, id: ValId) -> &Val { &self.vals[id.0 as usize] }
    pub fn neutral(&self, id: NeutId) -> &Neutral { &self.neutrals[id.0 as usize] }
    pub fn fresh_var(&mut self, level: u32) -> ValId { self.push_neutral(Neutral::Var(level)) }

    pub fn apply_closure(&mut self, c: &Closure, arg: ValId) -> ValId {
        let mut next = c.env.clone();
        next.push(arg);
        self.eval(&next, c.body)
    }

    pub fn apply(&mut self, f: ValId, arg: ValId) -> ValId {
        match self.val(f).clone() {
            Val::Lam { body, .. } => self.apply_closure(&body, arg),
            Val::WRec { motive, step, branch } => {
                let sub = self.apply(branch, arg);
                self.eval_w_elim(motive, step, sub)
            }
            Val::Neutral(nid) => self.push_neutral(Neutral::App(nid, arg)),
            _ => f,
        }
    }

    pub fn proj1(&mut self, p: ValId) -> ValId {
        match self.val(p).clone() {
            Val::Pair { fst, .. } => fst,
            Val::Neutral(nid) => self.push_neutral(Neutral::Proj1(nid)),
            _ => p,
        }
    }

    pub fn proj2(&mut self, p: ValId) -> ValId {
        match self.val(p).clone() {
            Val::Pair { snd, .. } => snd,
            Val::Neutral(nid) => self.push_neutral(Neutral::Proj2(nid)),
            _ => p,
        }
    }

    fn eval_nat_elim(&mut self, motive: ValId, base: ValId, step: ValId, target: ValId) -> ValId {
        match self.val(target).clone() {
            Val::Zero => base,
            Val::Succ(k) => {
                let ih = self.eval_nat_elim(motive, base, step, k);
                let sk = self.apply(step, k);
                self.apply(sk, ih)
            }
            Val::Neutral(nid) => self.push_neutral(Neutral::NatElim { motive, base, step, target: nid }),
            _ => base,
        }
    }

    fn eval_w_elim(&mut self, motive: ValId, step: ValId, target: ValId) -> ValId {
        match self.val(target).clone() {
            Val::Sup { label, branch } => {
                let rec = self.push_val(Val::WRec { motive, step, branch });
                let s1 = self.apply(step, label);
                let s2 = self.apply(s1, branch);
                self.apply(s2, rec)
            }
            Val::Neutral(nid) => self.push_neutral(Neutral::WElim { motive, step, target: nid }),
            _ => target,
        }
    }

    pub fn eval(&mut self, env: &[ValId], term: TermId) -> ValId {
        match self.arena.get(term) {
            CoreTerm::Var(DeBruijnIdx(i)) => env.get(env.len().saturating_sub(1 + i as usize)).copied().unwrap_or_else(|| self.fresh_var(i)),
            CoreTerm::Sym { id, ty } => self.push_neutral(Neutral::Sym { id, ty }),
            CoreTerm::Sort(u) => self.push_val(Val::Sort(u)),
            CoreTerm::Pi { usage, domain, codomain } => { let d = self.eval(env, domain); self.push_val(Val::Pi { usage, domain: d, codomain: Closure { env: env.to_vec(), body: codomain } }) }
            CoreTerm::Lam { usage, domain, body } => { let d = self.eval(env, domain); self.push_val(Val::Lam { usage, domain: d, body: Closure { env: env.to_vec(), body } }) }
            CoreTerm::App { func, arg } => { let (f, a) = (self.eval(env, func), self.eval(env, arg)); self.apply(f, a) }
            CoreTerm::Sigma { domain, codomain } => { let d = self.eval(env, domain); self.push_val(Val::Sigma { domain: d, codomain: Closure { env: env.to_vec(), body: codomain } }) }
            CoreTerm::Pair { fst, snd, .. } => { let (f, s) = (self.eval(env, fst), self.eval(env, snd)); self.push_val(Val::Pair { fst: f, snd: s }) }
            CoreTerm::Proj1(p) => { let v = self.eval(env, p); self.proj1(v) }
            CoreTerm::Proj2(p) => { let v = self.eval(env, p); self.proj2(v) }
            CoreTerm::Id { ty, lhs, rhs } => { let (t, l, r) = (self.eval(env, ty), self.eval(env, lhs), self.eval(env, rhs)); self.push_val(Val::Id { ty: t, lhs: l, rhs: r }) }
            CoreTerm::Refl { ty, term: x } => { let (t, xv) = (self.eval(env, ty), self.eval(env, x)); self.push_val(Val::Refl { ty: t, term: xv }) }
            CoreTerm::J { lhs, base, rhs, proof, .. } => {
                let (l, b, r, p) = (self.eval(env, lhs), self.eval(env, base), self.eval(env, rhs), self.eval(env, proof));
                match self.val(p).clone() {
                    Val::Refl { .. } => b,
                    Val::Neutral(nid) => self.push_neutral(Neutral::J { lhs: l, base: b, rhs: r, proof: nid }),
                    _ => b,
                }
            }
            CoreTerm::Empty => self.push_val(Val::Empty),
            CoreTerm::Absurd { motive, proof } => {
                let (m, p) = (self.eval(env, motive), self.eval(env, proof));
                match self.val(p).clone() { Val::Neutral(nid) => self.push_neutral(Neutral::Absurd { motive: m, proof: nid }), _ => m }
            }
            CoreTerm::Unit => self.push_val(Val::Unit),
            CoreTerm::Star => self.push_val(Val::Star),
            CoreTerm::Nat => self.push_val(Val::Nat),
            CoreTerm::Zero => self.push_val(Val::Zero),
            CoreTerm::Succ(n) => { let v = self.eval(env, n); self.push_val(Val::Succ(v)) }
            CoreTerm::NatElim { motive, base, step, target } => { let (m, b, s, t) = (self.eval(env, motive), self.eval(env, base), self.eval(env, step), self.eval(env, target)); self.eval_nat_elim(m, b, s, t) }
            CoreTerm::W { domain, codomain } => { let d = self.eval(env, domain); self.push_val(Val::W { domain: d, codomain: Closure { env: env.to_vec(), body: codomain } }) }
            CoreTerm::Sup { label, branch, .. } => { let (l, b) = (self.eval(env, label), self.eval(env, branch)); self.push_val(Val::Sup { label: l, branch: b }) }
            CoreTerm::WElim { motive, step, target } => { let (m, s, t) = (self.eval(env, motive), self.eval(env, step), self.eval(env, target)); self.eval_w_elim(m, s, t) }
            CoreTerm::Inductive { id, args } => { let ev = self.arena.slice(args).iter().map(|&a| self.eval(env, a)).collect(); self.push_val(Val::Inductive { id, args: ev }) }
            CoreTerm::Ctor { ind, ctor_idx, args } => { let ev = self.arena.slice(args).iter().map(|&a| self.eval(env, a)).collect(); self.push_val(Val::Ctor { ind, ctor_idx, args: ev }) }
            CoreTerm::Match { target, motive, branches } => {
                let (t, m) = (self.eval(env, target), self.eval(env, motive));
                let bs: Vec<ValId> = self.arena.slice(branches).iter().map(|&b| self.eval(env, b)).collect();
                match self.val(t).clone() {
                    Val::Ctor { ctor_idx, args, .. } => args.into_iter().fold(bs[ctor_idx as usize], |acc, a| self.apply(acc, a)),
                    Val::Neutral(nid) => self.push_neutral(Neutral::Match { target: nid, motive: m, branches: bs }),
                    _ => t,
                }
            }
            CoreTerm::Quote(t) => self.push_val(Val::Quote(t)),
            CoreTerm::Reflect(t) => { let v = self.eval(env, t); self.push_val(Val::Reflect(v)) }
            CoreTerm::Intrinsic { id, ty } => { let tv = self.eval(env, ty); self.push_val(Val::Intrinsic { id, ty: tv }) }
        }
    }

    pub fn conv(&mut self, d: u32, a: ValId, b: ValId) -> bool {
        if a == b { return true; }
        match (self.val(a).clone(), self.val(b).clone()) {
            (Val::Sort(u1), Val::Sort(u2)) => u1 == u2,
            (Val::Empty, Val::Empty) | (Val::Unit, Val::Unit) | (Val::Star, Val::Star) | (Val::Nat, Val::Nat) | (Val::Zero, Val::Zero) => true,
            (Val::Succ(x), Val::Succ(y)) | (Val::Reflect(x), Val::Reflect(y)) => self.conv(d, x, y),
            (Val::Pi { usage: u1, domain: d1, codomain: c1 }, Val::Pi { usage: u2, domain: d2, codomain: c2 }) => u1 == u2 && self.conv(d, d1, d2) && self.conv_cl(d, &c1, &c2),
            (Val::Lam { usage: u1, domain: d1, body: b1 }, Val::Lam { usage: u2, domain: d2, body: b2 }) => u1 == u2 && self.conv(d, d1, d2) && self.conv_cl(d, &b1, &b2),
            (Val::Sigma { domain: d1, codomain: c1 }, Val::Sigma { domain: d2, codomain: c2 }) | (Val::W { domain: d1, codomain: c1 }, Val::W { domain: d2, codomain: c2 }) => self.conv(d, d1, d2) && self.conv_cl(d, &c1, &c2),
            (Val::Pair { fst: f1, snd: s1 }, Val::Pair { fst: f2, snd: s2 }) => self.conv(d, f1, f2) && self.conv(d, s1, s2),
            (Val::Id { ty: t1, lhs: l1, rhs: r1 }, Val::Id { ty: t2, lhs: l2, rhs: r2 }) => self.conv(d, t1, t2) && self.conv(d, l1, l2) && self.conv(d, r1, r2),
            (Val::Refl { ty: t1, term: x1 }, Val::Refl { ty: t2, term: x2 }) => self.conv(d, t1, t2) && self.conv(d, x1, x2),
            (Val::Sup { label: l1, branch: b1 }, Val::Sup { label: l2, branch: b2 }) => self.conv(d, l1, l2) && self.conv(d, b1, b2),
            (Val::Inductive { id: i1, args: a1 }, Val::Inductive { id: i2, args: a2 }) => i1 == i2 && self.conv_slice(d, &a1, &a2),
            (Val::Ctor { ind: i1, ctor_idx: c1, args: a1 }, Val::Ctor { ind: i2, ctor_idx: c2, args: a2 }) => i1 == i2 && c1 == c2 && self.conv_slice(d, &a1, &a2),
            (Val::Quote(t1), Val::Quote(t2)) => t1 == t2,
            (Val::Intrinsic { id: i1, ty: t1 }, Val::Intrinsic { id: i2, ty: t2 }) => i1 == i2 && self.conv(d, t1, t2),
            (Val::Neutral(n1), Val::Neutral(n2)) => self.conv_neutral(d, n1, n2),
            _ => false,
        }
    }

    fn conv_cl(&mut self, d: u32, c1: &Closure, c2: &Closure) -> bool {
        let v = self.fresh_var(d);
        let (r1, r2) = (self.apply_closure(c1, v), self.apply_closure(c2, v));
        self.conv(d + 1, r1, r2)
    }

    fn conv_slice(&mut self, d: u32, a: &[ValId], b: &[ValId]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| self.conv(d, x, y))
    }

    fn conv_neutral(&mut self, d: u32, n1: NeutId, n2: NeutId) -> bool {
        match (self.neutral(n1).clone(), self.neutral(n2).clone()) {
            (Neutral::Var(l1), Neutral::Var(l2)) | (Neutral::Assumed(l1), Neutral::Assumed(l2)) => l1 == l2,
            (Neutral::Sym { id: i1, .. }, Neutral::Sym { id: i2, .. }) => i1 == i2,
            (Neutral::App(f1, a1), Neutral::App(f2, a2)) => self.conv_neutral(d, f1, f2) && self.conv(d, a1, a2),
            (Neutral::Proj1(p1), Neutral::Proj1(p2)) | (Neutral::Proj2(p1), Neutral::Proj2(p2)) => self.conv_neutral(d, p1, p2),
            (Neutral::J { lhs: l1, base: b1, rhs: r1, proof: p1 }, Neutral::J { lhs: l2, base: b2, rhs: r2, proof: p2 }) =>
                self.conv(d, l1, l2) && self.conv(d, b1, b2) && self.conv(d, r1, r2) && self.conv_neutral(d, p1, p2),
            (Neutral::Absurd { motive: m1, proof: p1 }, Neutral::Absurd { motive: m2, proof: p2 }) => self.conv(d, m1, m2) && self.conv_neutral(d, p1, p2),
            (Neutral::NatElim { motive: m1, base: b1, step: s1, target: t1 }, Neutral::NatElim { motive: m2, base: b2, step: s2, target: t2 }) =>
                self.conv(d, m1, m2) && self.conv(d, b1, b2) && self.conv(d, s1, s2) && self.conv_neutral(d, t1, t2),
            (Neutral::WElim { motive: m1, step: s1, target: t1 }, Neutral::WElim { motive: m2, step: s2, target: t2 }) =>
                self.conv(d, m1, m2) && self.conv(d, s1, s2) && self.conv_neutral(d, t1, t2),
            (Neutral::Match { target: t1, motive: m1, branches: b1 }, Neutral::Match { target: t2, motive: m2, branches: b2 }) =>
                self.conv_neutral(d, t1, t2) && self.conv(d, m1, m2) && self.conv_slice(d, &b1, &b2),
            _ => false,
        }
    }

    pub fn quote(&mut self, d: u32, id: ValId, out: &mut TermArena, sp: Span) -> TermId {
        match self.val(id).clone() {
            Val::Sort(u) => out.alloc(CoreTerm::Sort(u), sp),
            Val::Empty => out.alloc(CoreTerm::Empty, sp),
            Val::Unit => out.alloc(CoreTerm::Unit, sp),
            Val::Star => out.alloc(CoreTerm::Star, sp),
            Val::Nat => out.alloc(CoreTerm::Nat, sp),
            Val::Zero => out.alloc(CoreTerm::Zero, sp),
            Val::Succ(n) => { let q = self.quote(d, n, out, sp); out.alloc(CoreTerm::Succ(q), sp) }
            Val::Neutral(nid) => match self.neutral(nid).clone() {
                Neutral::Var(lvl) | Neutral::Assumed(lvl) => out.alloc(CoreTerm::Var(DeBruijnIdx(d.saturating_sub(lvl + 1))), sp),
                Neutral::Sym { id, ty } => out.alloc(CoreTerm::Sym { id, ty }, sp),
                _ => out.alloc(CoreTerm::Unit, sp),
            },
            _ => out.alloc(CoreTerm::Unit, sp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dedukt_span::FileId;

    #[test]
    fn nbe_beta_j_and_neutral_sym() {
        let sp = Span::new(FileId(0), 0, 0);
        let mut a = TermArena::new();
        let nat = a.alloc(CoreTerm::Nat, sp);
        let z = a.alloc(CoreTerm::Zero, sp);
        let (x, y) = (a.alloc(CoreTerm::Sym { id: SymId(1), ty: nat }, sp), a.alloc(CoreTerm::Sym { id: SymId(2), ty: nat }, sp));
        let v0 = a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp);
        let id_fn = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: nat, body: v0 }, sp);
        let app = a.alloc(CoreTerm::App { func: id_fn, arg: z }, sp);
        let refl_z = a.alloc(CoreTerm::Refl { ty: nat, term: z }, sp);
        let j = a.alloc(CoreTerm::J { ty: nat, lhs: z, motive: nat, base: z, rhs: z, proof: refl_z }, sp);
        let mut nbe = NbeEngine::new(&a);
        let (vz, vapp, vj, vx, vy) = (nbe.eval(&[], z), nbe.eval(&[], app), nbe.eval(&[], j), nbe.eval(&[], x), nbe.eval(&[], y));
        assert!(nbe.conv(0, vapp, vz) && nbe.conv(0, vj, vz) && nbe.conv(0, vx, vx) && !nbe.conv(0, vx, vy));
    }
}
