//! Arena-backed Lowered IR (LIR) and execution annotation metadata (Spec §12–14).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span { pub file_id: u32, pub start: u32, pub end: u32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LirId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InstrId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntrinsicId(pub u32);

/// Authoritative v0.1 computational annotations (Spec §13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExecAnnotation { Numeric, Compile, Parallel, Gpu, Exact, Approximate, Verified }

impl ExecAnnotation {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim_start_matches('@') {
            "numeric" => Some(Self::Numeric),
            "compile" => Some(Self::Compile),
            "parallel" => Some(Self::Parallel),
            "gpu" => Some(Self::Gpu),
            "exact" => Some(Self::Exact),
            "approximate" => Some(Self::Approximate),
            "verified" => Some(Self::Verified),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrecisionSpec { Binary64, Binary32, ArbitraryBits(u32) }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumericBackend { Stage0VmF64, CpuSimd, GpuKernel, ExternalBlas }

#[derive(Debug, Clone, PartialEq)]
pub enum LirExpr {
    Unit,
    NatLit(u64),
    ExactInt(i64),
    ApproxF64 { value: f64, precision: PrecisionSpec, error_bound: Option<f64>, backend: NumericBackend },
    Local(u32),
    Lam { param_count: u16, body: LirId },
    App { func: LirId, args: Vec<LirId> },
    Ctor { tag: u32, fields: Vec<LirId> },
    Match { scrutinee: LirId, branches: Vec<(u32, LirId)> },
    NatAdd(LirId, LirId),
    NatSub(LirId, LirId),
    IntrinsicCall { id: IntrinsicId, args: Vec<LirId> },
    UniqueAlloc { len: LirId, init: LirId },
    UniqueSetInPlace { buf: LirId, index: LirId, value: LirId },
    UniqueGet { buf: LirId, index: LirId },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LirStmt {
    Let { slot: u32, expr: LirId },
    MutateInPlace { buf_slot: u32, index: LirId, value: LirId },
    Return(LirId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LirFunc {
    pub name: String,
    pub annotations: Vec<ExecAnnotation>,
    pub params: u16,
    pub erased_params: u16,
    pub body: LirId,
    pub span: Span,
}

#[derive(Debug, Default, Clone)]
pub struct LirArena { exprs: Vec<LirExpr>, stmts: Vec<LirStmt>, spans: Vec<Span> }

impl LirArena {
    pub fn alloc_expr(&mut self, expr: LirExpr, span: Span) -> LirId {
        let id = LirId(self.exprs.len() as u32);
        self.exprs.push(expr);
        self.spans.push(span);
        id
    }
    pub fn alloc_stmt(&mut self, stmt: LirStmt) -> InstrId {
        let id = InstrId(self.stmts.len() as u32);
        self.stmts.push(stmt);
        id
    }
    pub fn expr(&self, id: LirId) -> &LirExpr { &self.exprs[id.0 as usize] }
    pub fn span(&self, id: LirId) -> Span { self.spans[id.0 as usize] }
    pub fn len(&self) -> usize { self.exprs.len() }
    pub fn is_empty(&self) -> bool { self.exprs.is_empty() }
}

#[derive(Debug, Default, Clone)]
pub struct LirModule { pub arena: LirArena, pub functions: Vec<LirFunc> }

impl fmt::Display for LirExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unit => write!(f, "()"),
            Self::NatLit(n) => write!(f, "{n}_nat"),
            Self::ExactInt(i) => write!(f, "{i}_int"),
            Self::ApproxF64 { value, precision, .. } => write!(f, "approx({value}, {precision:?})"),
            Self::Local(idx) => write!(f, "%{idx}"),
            Self::Lam { param_count, body } => write!(f, "lam({param_count}) -> #{}", body.0),
            Self::App { func, args } => write!(f, "app(#{}, {} args)", func.0, args.len()),
            Self::Ctor { tag, fields } => write!(f, "ctor#{tag}({} fields)", fields.len()),
            Self::Match { scrutinee, branches } => write!(f, "match #{} ({} arms)", scrutinee.0, branches.len()),
            Self::NatAdd(a, b) => write!(f, "nat_add(#{}, #{})", a.0, b.0),
            Self::NatSub(a, b) => write!(f, "nat_sub(#{}, #{})", a.0, b.0),
            Self::IntrinsicCall { id, args } => write!(f, "@lower#{}({} args)", id.0, args.len()),
            Self::UniqueAlloc { len, init } => write!(f, "unique_alloc(#{}, #{})", len.0, init.0),
            Self::UniqueSetInPlace { buf, index, value } => write!(f, "unique_set!(#{}, #{}, #{})", buf.0, index.0, value.0),
            Self::UniqueGet { buf, index } => write!(f, "unique_get(#{}, #{})", buf.0, index.0),
        }
    }
}
