use dedukt_kernel::{
    Context, CoreTerm, DeBruijnIdx, KernelErrorCode, Provenance, SymId, TermArena, TypeChecker,
    UniverseLevel, Usage, VerifiedModule,
};
use dedukt_span::{FileId, Span};

fn sp() -> Span { Span::new(FileId(0), 0, 0) }

#[test]
fn theorem_identity_equality_nat() {
    let mut a = TermArena::new();
    let nat = a.alloc(CoreTerm::Nat, sp());
    let v0 = a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp());
    let id_xx = a.alloc(CoreTerm::Id { ty: nat, lhs: v0, rhs: v0 }, sp());
    let ty = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: nat, codomain: id_xx }, sp());
    let refl = a.alloc(CoreTerm::Refl { ty: nat, term: v0 }, sp());
    let proof = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: nat, body: refl }, sp());
    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    let item = tc.verify_theorem(&mut ctx, "IdentityEquality".into(), ty, proof, false).unwrap();
    assert_eq!(item.provenance, Provenance::Proven);
}

#[test]
fn j_eliminator_equality_symmetry() {
    let mut a = TermArena::new();
    let t0 = a.alloc(CoreTerm::Sort(UniverseLevel(0)), sp());
    let (v0, v1, v2, v3, v4, v5) = (
        a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp()),
        a.alloc(CoreTerm::Var(DeBruijnIdx(1)), sp()),
        a.alloc(CoreTerm::Var(DeBruijnIdx(2)), sp()),
        a.alloc(CoreTerm::Var(DeBruijnIdx(3)), sp()),
        a.alloc(CoreTerm::Var(DeBruijnIdx(4)), sp()),
        a.alloc(CoreTerm::Var(DeBruijnIdx(5)), sp()),
    );
    let id_xy = a.alloc(CoreTerm::Id { ty: v2, lhs: v1, rhs: v0 }, sp());
    let id_yx_ty = a.alloc(CoreTerm::Id { ty: v3, lhs: v1, rhs: v2 }, sp());
    let pi_p = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: id_xy, codomain: id_yx_ty }, sp());
    let pi_y = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: v1, codomain: pi_p }, sp());
    let pi_x = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: v0, codomain: pi_y }, sp());
    let symm_ty = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: t0, codomain: pi_x }, sp());

    let mot_dom = a.alloc(CoreTerm::Id { ty: v4, lhs: v3, rhs: v0 }, sp());
    let mot_ret = a.alloc(CoreTerm::Id { ty: v5, lhs: v1, rhs: v4 }, sp());
    let mot_in = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: mot_dom, body: mot_ret }, sp());
    let motive = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: v3, body: mot_in }, sp());
    let base = a.alloc(CoreTerm::Refl { ty: v3, term: v2 }, sp());
    let j = a.alloc(CoreTerm::J { ty: v3, lhs: v2, motive, base, rhs: v1, proof: v0 }, sp());
    let lam_p = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: id_xy, body: j }, sp());
    let lam_y = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: v1, body: lam_p }, sp());
    let lam_x = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: v0, body: lam_y }, sp());
    let symm = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: t0, body: lam_x }, sp());

    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    let expected = tc.eval(&ctx, symm_ty);
    assert!(tc.check(&mut ctx, symm, expected).is_ok());
}

#[test]
fn sigma_pair_nat_elim_and_w_type() {
    let mut a = TermArena::new();
    let (nat, z, unit, star, emp) = (
        a.alloc(CoreTerm::Nat, sp()),
        a.alloc(CoreTerm::Zero, sp()),
        a.alloc(CoreTerm::Unit, sp()),
        a.alloc(CoreTerm::Star, sp()),
        a.alloc(CoreTerm::Empty, sp()),
    );
    let v0 = a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp());
    let id_n0 = a.alloc(CoreTerm::Id { ty: nat, lhs: v0, rhs: z }, sp());
    let sig = a.alloc(CoreTerm::Sigma { domain: nat, codomain: id_n0 }, sp());
    let r0 = a.alloc(CoreTerm::Refl { ty: nat, term: z }, sp());
    let pair = a.alloc(CoreTerm::Pair { fst: z, snd: r0, sigma_ty: sig }, sp());
    let p1 = a.alloc(CoreTerm::Proj1(pair), sp());
    let p2 = a.alloc(CoreTerm::Proj2(pair), sp());

    let mot_nat = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: nat, body: nat }, sp());
    let step_in = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: nat, body: a.alloc(CoreTerm::Var(DeBruijnIdx(1)), sp()) }, sp());
    let step = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: nat, body: step_in }, sp());
    let one = a.alloc(CoreTerm::Succ(z), sp());
    let pred_one = a.alloc(CoreTerm::NatElim { motive: mot_nat, base: z, step, target: one }, sp());

    let w_ty = a.alloc(CoreTerm::W { domain: unit, codomain: emp }, sp());
    let br = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: emp, body: a.alloc(CoreTerm::Absurd { motive: w_ty, proof: v0 }, sp()) }, sp());
    let sup = a.alloc(CoreTerm::Sup { label: star, branch: br, w_ty }, sp());

    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    assert!(tc.infer(&mut ctx, pair).is_ok());
    assert!(tc.infer(&mut ctx, p1).is_ok());
    assert!(tc.infer(&mut ctx, p2).is_ok());
    assert!(tc.infer(&mut ctx, pred_one).is_ok());
    let (v_pred, v_z) = (tc.eval(&ctx, pred_one), tc.eval(&ctx, z));
    assert!(tc.nbe.conv(0, v_pred, v_z));
    assert!(tc.infer(&mut ctx, sup).is_ok());
}

#[test]
fn constructive_negation_and_scoped_assumption_provenance() {
    let mut a = TermArena::new();
    let (emp, nat, v0) = (a.alloc(CoreTerm::Empty, sp()), a.alloc(CoreTerm::Nat, sp()), a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp()));
    let not_emp = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: emp, codomain: emp }, sp());
    let id_emp = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: emp, body: v0 }, sp());
    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    let expected = tc.eval(&ctx, not_emp);
    assert!(tc.check(&mut ctx, id_emp, expected).is_ok());

    let v_nat = tc.eval(&ctx, nat);
    tc.nbe.push_val(dedukt_kernel::Val::Nat);
    ctx.push_assumed(v_nat, &mut tc.nbe);
    let err = tc.verify_theorem(&mut ctx, "Leaked".into(), nat, v0, false).unwrap_err();
    assert_eq!(err.code, KernelErrorCode::E0212);
    let item = tc.verify_theorem(&mut ctx, "LocalHyp".into(), nat, v0, true).unwrap();
    let mut module = VerifiedModule::default();
    module.push_item(item);
    assert_eq!(module.definitions.len(), 0);
    assert_eq!(module.assumptions.len(), 1);
}

#[test]
fn negative_reject_type_in_type_and_invalid_refl() {
    let mut a = TermArena::new();
    let t0 = a.alloc(CoreTerm::Sort(UniverseLevel(0)), sp());
    let nat = a.alloc(CoreTerm::Nat, sp());
    let z = a.alloc(CoreTerm::Zero, sp());
    let one = a.alloc(CoreTerm::Succ(z), sp());
    let bad_eq = a.alloc(CoreTerm::Id { ty: nat, lhs: z, rhs: one }, sp());
    let refl_z = a.alloc(CoreTerm::Refl { ty: nat, term: z }, sp());
    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    let v_t0 = tc.eval(&ctx, t0);
    assert_eq!(tc.check(&mut ctx, t0, v_t0).unwrap_err().code, KernelErrorCode::E0201);
    let v_bad = tc.eval(&ctx, bad_eq);
    assert_eq!(tc.check(&mut ctx, refl_z, v_bad).unwrap_err().code, KernelErrorCode::E0202);
}

#[test]
fn negative_reject_prop_eq_as_def_eq_and_proof_irrelevance() {
    let mut a = TermArena::new();
    let nat = a.alloc(CoreTerm::Nat, sp());
    let x = a.alloc(CoreTerm::Sym { id: SymId(1), ty: nat }, sp());
    let y = a.alloc(CoreTerm::Sym { id: SymId(2), ty: nat }, sp());
    let eq_xy = a.alloc(CoreTerm::Id { ty: nat, lhs: x, rhs: y }, sp());
    let refl_x = a.alloc(CoreTerm::Refl { ty: nat, term: x }, sp());
    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    let v_eq_xy = tc.eval(&ctx, eq_xy);
    ctx.push_assumed(v_eq_xy, &mut tc.nbe);
    assert_eq!(tc.check(&mut ctx, refl_x, v_eq_xy).unwrap_err().code, KernelErrorCode::E0202);

    // Distinct proofs p1, p2 of the same proposition P must NOT be equated via proof irrelevance.
    let p_ty = a.alloc(CoreTerm::Unit, sp());
    let v_p = tc.eval(&ctx, p_ty);
    ctx.push_assumed(v_p, &mut tc.nbe); // p1 (idx 1)
    ctx.push_assumed(v_p, &mut tc.nbe); // p2 (idx 0)
    let p1 = a.alloc(CoreTerm::Var(DeBruijnIdx(1)), sp());
    let p2 = a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp());
    let eq_p1_p2 = a.alloc(CoreTerm::Id { ty: p_ty, lhs: p1, rhs: p2 }, sp());
    let refl_p1 = a.alloc(CoreTerm::Refl { ty: p_ty, term: p1 }, sp());
    let v_eq_p = tc.eval(&ctx, eq_p1_p2);
    assert_eq!(tc.check(&mut ctx, refl_p1, v_eq_p).unwrap_err().code, KernelErrorCode::E0202);
}

#[test]
fn negative_reject_ungrounded_negation_ill_typed_elims_and_usage() {
    let mut a = TermArena::new();
    let (nat, z, emp, star) = (
        a.alloc(CoreTerm::Nat, sp()), a.alloc(CoreTerm::Zero, sp()),
        a.alloc(CoreTerm::Empty, sp()), a.alloc(CoreTerm::Star, sp()),
    );
    let v0 = a.alloc(CoreTerm::Var(DeBruijnIdx(0)), sp());
    let not_nat = a.alloc(CoreTerm::Pi { usage: Usage::Unrestricted, domain: nat, codomain: emp }, sp());
    let bogus_not = a.alloc(CoreTerm::Lam { usage: Usage::Unrestricted, domain: nat, body: star }, sp());
    let bad_app = a.alloc(CoreTerm::App { func: z, arg: z }, sp());
    let bad_proj = a.alloc(CoreTerm::Proj1(z), sp());
    let bad_j = a.alloc(CoreTerm::J { ty: nat, lhs: z, motive: nat, base: z, rhs: z, proof: z }, sp());
    let bad_absurd = a.alloc(CoreTerm::Absurd { motive: nat, proof: star }, sp());

    let erased_pi = a.alloc(CoreTerm::Pi { usage: Usage::Erased, domain: nat, codomain: nat }, sp());
    let bad_erased = a.alloc(CoreTerm::Lam { usage: Usage::Erased, domain: nat, body: v0 }, sp());
    let sig_nn = a.alloc(CoreTerm::Sigma { domain: nat, codomain: nat }, sp());
    let dup = a.alloc(CoreTerm::Pair { fst: v0, snd: v0, sigma_ty: sig_nn }, sp());
    let uniq_pi = a.alloc(CoreTerm::Pi { usage: Usage::Unique, domain: nat, codomain: sig_nn }, sp());
    let bad_uniq = a.alloc(CoreTerm::Lam { usage: Usage::Unique, domain: nat, body: dup }, sp());

    let mut tc = TypeChecker::new(&a);
    let mut ctx = Context::new();
    let (v_not, v_ep, v_up) = (tc.eval(&ctx, not_nat), tc.eval(&ctx, erased_pi), tc.eval(&ctx, uniq_pi));
    assert_eq!(tc.check(&mut ctx, bogus_not, v_not).unwrap_err().code, KernelErrorCode::E0202);
    assert_eq!(tc.infer(&mut ctx, bad_app).unwrap_err().code, KernelErrorCode::E0204);
    assert_eq!(tc.infer(&mut ctx, bad_proj).unwrap_err().code, KernelErrorCode::E0205);
    assert_eq!(tc.infer(&mut ctx, bad_j).unwrap_err().code, KernelErrorCode::E0206);
    assert_eq!(tc.infer(&mut ctx, bad_absurd).unwrap_err().code, KernelErrorCode::E0207);
    assert_eq!(tc.check(&mut ctx, bad_erased, v_ep).unwrap_err().code, KernelErrorCode::E0301);
    assert_eq!(tc.check(&mut ctx, bad_uniq, v_up).unwrap_err().code, KernelErrorCode::E0302);
}
