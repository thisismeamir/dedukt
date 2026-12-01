//! Versioned `@lower` intrinsic registry (ADR-0003 & YAML-only schema).

use crate::ir::IntrinsicId;

pub const INTRINSIC_SCHEMA_YAML: &str = include_str!("../schemas/lower_intrinsics.yaml");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntrinsicSpec {
    pub id: IntrinsicId,
    pub name: &'static str,
    pub arity: u8,
    pub approx_result: bool,
    pub unique_in_place: bool,
}

#[derive(Debug, Clone)]
pub struct IntrinsicRegistry { specs: Vec<IntrinsicSpec> }

impl Default for IntrinsicRegistry {
    fn default() -> Self {
        Self {
            specs: vec![
                IntrinsicSpec { id: IntrinsicId(1), name: "f64_add", arity: 2, approx_result: true, unique_in_place: false },
                IntrinsicSpec { id: IntrinsicId(2), name: "f64_mul", arity: 2, approx_result: true, unique_in_place: false },
                IntrinsicSpec { id: IntrinsicId(3), name: "array_alloc", arity: 2, approx_result: false, unique_in_place: true },
                IntrinsicSpec { id: IntrinsicId(4), name: "array_set_inplace", arity: 3, approx_result: false, unique_in_place: true },
                IntrinsicSpec { id: IntrinsicId(5), name: "simd_map", arity: 2, approx_result: true, unique_in_place: true },
            ],
        }
    }
}

impl IntrinsicRegistry {
    pub fn lookup_id(&self, id: IntrinsicId) -> Option<&IntrinsicSpec> { self.specs.iter().find(|s| s.id == id) }
    pub fn lookup_name(&self, name: &str) -> Option<&IntrinsicSpec> { self.specs.iter().find(|s| s.name == name) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{ExecAnnotation, LirArena, LirExpr, Span};

    #[test]
    fn arena_display_and_registry_lookup() {
        let mut arena = LirArena::default();
        let a = arena.alloc_expr(LirExpr::NatLit(7), Span::default());
        let b = arena.alloc_expr(LirExpr::NatLit(5), Span::default());
        let sum = arena.alloc_expr(LirExpr::NatAdd(a, b), Span::default());
        assert_eq!(arena.expr(sum).to_string(), "nat_add(#0, #1)");
        assert_eq!(ExecAnnotation::from_name("@numeric"), Some(ExecAnnotation::Numeric));
        assert_eq!(ExecAnnotation::from_name("@unknown"), None);
        let reg = IntrinsicRegistry::default();
        assert_eq!(reg.lookup_name("f64_add").unwrap().id, IntrinsicId(1));
        assert!(INTRINSIC_SCHEMA_YAML.contains("schema_version: 1"));
    }
}
