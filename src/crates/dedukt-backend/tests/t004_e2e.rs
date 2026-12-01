//! End-to-end positive and negative tests for T004 (Lowering, Runtime & Stage 0 VM).

use dedukt_backend::diagnostics::{
    E_APPROX_TO_EXACT_COERCION, E_CONFLICTING_NUMERIC_ANNOTATIONS, E_NON_UNIQUE_INPLACE_MUTATION,
    E_OPEN_SYMBOL_IN_CLOSED_EXEC, E_UNKNOWN_LOWER_INTRINSIC, E_UNKNOWN_REQUIRED_ANNOTATION,
};
use dedukt_backend::intrinsics::IntrinsicRegistry;
use dedukt_backend::ir::{IntrinsicId, Span};
use dedukt_backend::lower::{
    lower_verified_module, AnnotationAttr, CoreArena, CoreTerm, SymId, Usage, VerifiedDef,
    VerifiedModule,
};
use dedukt_backend::vm::{compile_function, Stage0Vm};
use dedukt_runtime::value::{ApproxValue, RuntimeBackend, RuntimePrecision, RuntimeValue};

fn span(s: u32, e: u32) -> Span {
    Span { file_id: 1, start: s, end: e }
}

#[test]
fn positive_closed_nat_and_inductive_match() {
    let mut arena = CoreArena::default();
    let tag_true = arena.alloc(CoreTerm::Ctor { tag: 1, args: vec![] }, span(0, 4));
    let n10 = arena.alloc(CoreTerm::NatLit(10), span(5, 7));
    let n32 = arena.alloc(CoreTerm::NatLit(32), span(8, 10));
    let sum = arena.alloc(CoreTerm::NatAdd(n10, n32), span(5, 10));
    let zero = arena.alloc(CoreTerm::NatLit(0), span(11, 12));
    let body = arena.alloc(
        CoreTerm::Match { target: tag_true, branches: vec![(0, zero), (1, sum)] },
        span(0, 12),
    );
    let module = VerifiedModule {
        arena,
        defs: vec![VerifiedDef {
            name: "choose_sum".into(),
            annotations: vec![AnnotationAttr { name: "@exact".into(), required: true, span: span(0, 6) }],
            params: vec![],
            body,
            span: span(0, 12),
        }],
    };
    let lir = lower_verified_module(&module, &IntrinsicRegistry::default()).unwrap();
    let chunk = compile_function(&lir, 0).unwrap();
    let mut vm = Stage0Vm::default();
    assert_eq!(vm.execute(&chunk, &[]).unwrap(), RuntimeValue::ExactNat(42));
}

#[test]
fn positive_explicit_erased_parameter_stripped() {
    let mut arena = CoreArena::default();
    let x = arena.alloc(CoreTerm::Var(0), span(0, 1));
    let one = arena.alloc(CoreTerm::NatLit(1), span(2, 3));
    let body = arena.alloc(CoreTerm::NatAdd(x, one), span(0, 3));
    let module = VerifiedModule {
        arena,
        defs: vec![VerifiedDef {
            name: "inc_verified".into(),
            annotations: vec![AnnotationAttr { name: "@verified".into(), required: true, span: span(0, 9) }],
            params: vec![Usage::Unrestricted, Usage::Erased],
            body,
            span: span(0, 10),
        }],
    };
    let lir = lower_verified_module(&module, &IntrinsicRegistry::default()).unwrap();
    assert_eq!(lir.functions[0].params, 1);
    assert_eq!(lir.functions[0].erased_params, 1);
    let chunk = compile_function(&lir, 0).unwrap();
    let mut vm = Stage0Vm::default();
    assert_eq!(vm.execute(&chunk, &[RuntimeValue::ExactNat(41)]).unwrap(), RuntimeValue::ExactNat(42));
}

#[test]
fn positive_approx_metadata_and_unique_buffer_zero_realloc() {
    let mut arena = CoreArena::default();
    let a = arena.alloc(CoreTerm::ApproxLit { value: 1.5, error_bound: Some(1e-12) }, span(0, 3));
    let b = arena.alloc(CoreTerm::ApproxLit { value: 2.5, error_bound: Some(1e-12) }, span(4, 7));
    let add = arena.alloc(
        CoreTerm::Intrinsic { id: IntrinsicId(1), args: vec![a, b], target_usage: Usage::Unrestricted },
        span(0, 7),
    );
    let len = arena.alloc(CoreTerm::NatLit(4), span(8, 9));
    let alloc = arena.alloc(
        CoreTerm::Intrinsic { id: IntrinsicId(3), args: vec![len, a], target_usage: Usage::Unique },
        span(8, 12),
    );
    let idx = arena.alloc(CoreTerm::NatLit(2), span(13, 14));
    let set = arena.alloc(
        CoreTerm::Intrinsic { id: IntrinsicId(4), args: vec![alloc, idx, add], target_usage: Usage::Unique },
        span(8, 20),
    );
    let module = VerifiedModule {
        arena,
        defs: vec![
            VerifiedDef {
                name: "approx_sum".into(),
                annotations: vec![AnnotationAttr { name: "@numeric".into(), required: true, span: span(0, 8) }],
                params: vec![], body: add, span: span(0, 7),
            },
            VerifiedDef {
                name: "update_buf".into(),
                annotations: vec![AnnotationAttr { name: "@approximate".into(), required: true, span: span(0, 12) }],
                params: vec![], body: set, span: span(0, 20),
            },
        ],
    };
    let lir = lower_verified_module(&module, &IntrinsicRegistry::default()).unwrap();
    let mut vm = Stage0Vm::default();
    let sum_val = vm.execute(&compile_function(&lir, 0).unwrap(), &[]).unwrap().as_approx().unwrap();
    assert_eq!(sum_val.value, 4.0);
    assert_eq!(sum_val.precision, RuntimePrecision::Binary64);
    assert_eq!(sum_val.backend, RuntimeBackend::Stage0VmF64);
    assert!(sum_val.error_bound.unwrap() > 2e-12);

    let RuntimeValue::UniqueBuf(handle) = vm.execute(&compile_function(&lir, 1).unwrap(), &[]).unwrap() else {
        panic!("expected UniqueBuf");
    };
    let ptr_before = vm.buffers.data_ptr_addr(handle).unwrap();
    vm.buffers.set_in_place(handle, 2, 9.0).unwrap();
    assert_eq!(vm.buffers.data_ptr_addr(handle).unwrap(), ptr_before);
    assert_eq!(vm.buffers.get(handle, 2).unwrap(), 9.0);
}

#[test]
fn negative_rejects_approx_to_exact_coercion() {
    let mut arena = CoreArena::default();
    let approx = arena.alloc(CoreTerm::ApproxLit { value: 3.14, error_bound: None }, span(10, 14));
    let module = VerifiedModule {
        arena,
        defs: vec![VerifiedDef {
            name: "bad_exact".into(),
            annotations: vec![AnnotationAttr { name: "@exact".into(), required: true, span: span(0, 6) }],
            params: vec![], body: approx, span: span(0, 14),
        }],
    };
    assert_eq!(lower_verified_module(&module, &IntrinsicRegistry::default()).unwrap_err().code, E_APPROX_TO_EXACT_COERCION);

    let rt_val = RuntimeValue::Approx(ApproxValue {
        value: 3.14, precision: RuntimePrecision::Binary64, error_bound: None, backend: RuntimeBackend::Stage0VmF64,
    });
    assert!(rt_val.as_exact_nat().is_err());
}

#[test]
fn negative_rejects_unknown_annotation_open_sym_and_bad_intrinsics() {
    let reg = IntrinsicRegistry::default();
    let mut a1 = CoreArena::default();
    let u = a1.alloc(CoreTerm::UnitVal, span(0, 2));
    let m1 = VerifiedModule {
        arena: a1,
        defs: vec![VerifiedDef {
            name: "bad_annot".into(),
            annotations: vec![AnnotationAttr { name: "@quantum_magic".into(), required: true, span: span(0, 14) }],
            params: vec![], body: u, span: span(0, 14),
        }],
    };
    assert_eq!(lower_verified_module(&m1, &reg).unwrap_err().code, E_UNKNOWN_REQUIRED_ANNOTATION);

    let mut a2 = CoreArena::default();
    let sym = a2.alloc(CoreTerm::Sym(SymId(9)), span(0, 1));
    let m2 = VerifiedModule {
        arena: a2,
        defs: vec![VerifiedDef { name: "open_sym".into(), annotations: vec![], params: vec![], body: sym, span: span(0, 1) }],
    };
    assert_eq!(lower_verified_module(&m2, &reg).unwrap_err().code, E_OPEN_SYMBOL_IN_CLOSED_EXEC);

    let mut a3 = CoreArena::default();
    let bad_intr = a3.alloc(CoreTerm::Intrinsic { id: IntrinsicId(999), args: vec![], target_usage: Usage::Unrestricted }, span(0, 5));
    let m3 = VerifiedModule {
        arena: a3,
        defs: vec![VerifiedDef { name: "bad_intr".into(), annotations: vec![], params: vec![], body: bad_intr, span: span(0, 5) }],
    };
    assert_eq!(lower_verified_module(&m3, &reg).unwrap_err().code, E_UNKNOWN_LOWER_INTRINSIC);

    let mut a4 = CoreArena::default();
    let u4 = a4.alloc(CoreTerm::UnitVal, span(0, 2));
    let m4 = VerifiedModule {
        arena: a4,
        defs: vec![VerifiedDef {
            name: "conflict".into(),
            annotations: vec![
                AnnotationAttr { name: "@exact".into(), required: true, span: span(0, 6) },
                AnnotationAttr { name: "@approximate".into(), required: true, span: span(7, 19) },
            ],
            params: vec![], body: u4, span: span(0, 19),
        }],
    };
    assert_eq!(lower_verified_module(&m4, &reg).unwrap_err().code, E_CONFLICTING_NUMERIC_ANNOTATIONS);

    let mut a5 = CoreArena::default();
    let z = a5.alloc(CoreTerm::NatLit(0), span(0, 1));
    let non_uniq = a5.alloc(CoreTerm::Intrinsic { id: IntrinsicId(4), args: vec![z, z, z], target_usage: Usage::Unrestricted }, span(0, 5));
    let m5 = VerifiedModule {
        arena: a5,
        defs: vec![VerifiedDef { name: "bad_uniq".into(), annotations: vec![], params: vec![], body: non_uniq, span: span(0, 5) }],
    };
    assert_eq!(lower_verified_module(&m5, &reg).unwrap_err().code, E_NON_UNIQUE_INPLACE_MUTATION);
}
