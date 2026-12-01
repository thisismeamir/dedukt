use dedukt_span::FileId;
use dedukt_syntax::{parse, to_yaml_snapshot};

#[test]
fn parses_spec_section_20_integrated_example() {
    let src = r#"
property Associative { }
property Commutative { }
operator binary +;

@context LinearAlgebra {
    binary Tensorial {
        operator: +;
        domain: (Tensor, Tensor) -> Tensor;
        properties {
            Associative;
            Commutative;
        }
    }
    assume (+_Tensorial) :: Associative;
}

@context TensorAnalysis extends LinearAlgebra {
    A : Tensor;
    B : Tensor;
    C : Tensor;
    result {
        return@name : String = "Tensorial addition";
        return (A +_LinearAlgebra.Tensorial B) +_Tensorial C;
    }
}

@symbolic
algorithm RearrangeTensorialAddition (e : Expr Tensor) {
    rewrite TensorialAssociativity in e;
}
"#;
    let res = parse(FileId(0), src);
    assert!(res.diagnostics.is_empty(), "diagnostics: {:?}", res.diagnostics);
    assert_eq!(res.cst.reconstruct(res.root, src), src);
    let yaml = to_yaml_snapshot(&res, src);
    assert!(yaml.contains("roundtrip_lossless: true"));
    assert!(yaml.contains("kind: context"));
    assert!(yaml.contains("kind: symbolic"));
}

#[test]
fn parses_theorem_universes_notation_and_def_blocks() {
    let src = r#"
universe Type0;
notation Integral { a : Bound, b : Bound, x : Integrand -> `\int_a^b x`; }
theorem IdentityEquality (x : Nat) : x = x { proof { refl; } }
x {
    return@name : String = "variable";
    when { context contains Type0 -> return 3; };
    return : Int = 2;
}
"#;
    let res = parse(FileId(1), src);
    assert!(res.diagnostics.is_empty(), "diagnostics: {:?}", res.diagnostics);
    assert_eq!(res.cst.reconstruct(res.root, src), src);
    let yaml = to_yaml_snapshot(&res, src);
    assert!(yaml.contains("kind: universe"));
    assert!(yaml.contains("kind: notation"));
    assert!(yaml.contains("kind: theorem"));
    assert!(yaml.contains("kind: def_block"));
}

#[test]
fn recovers_from_negative_syntax_cases_with_e01xx_diagnostics() {
    for (src, expected_code) in [
        ("universe Type0", "E0125"),
        ("@context Broken { A : Tensor;", "E0126"),
        ("x = A +_ B;", "E0110"),
        ("x = A +_123 B;", "E0111"),
        ("x = (A + B;", "E0121"),
    ] {
        let res = parse(FileId(2), src);
        assert_eq!(res.cst.reconstruct(res.root, src), src);
        assert!(res.diagnostics.iter().any(|d| d.code == expected_code), "expected {expected_code} for {src}");
        assert!(to_yaml_snapshot(&res, src).contains(expected_code));
    }
}
