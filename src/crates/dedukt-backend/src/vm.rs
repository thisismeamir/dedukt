//! Stage 0 bytecode compiler and deterministic stack VM interpreter.

use crate::diagnostics::{BackendDiagnostic, E_APPROX_TO_EXACT_COERCION, E_UNKNOWN_LOWER_INTRINSIC};
use crate::ir::{IntrinsicId, LirExpr, LirId, LirModule, NumericBackend, PrecisionSpec, Span};
use dedukt_runtime::buffer::UniqueBufferPool;
use dedukt_runtime::value::{ApproxValue, RuntimeBackend, RuntimeError, RuntimePrecision, RuntimeValue};

#[derive(Debug, Clone, PartialEq)]
pub enum OpCode {
    PushUnit, PushNat(u64), PushInt(i64), PushApprox(ApproxValue), LoadLocal(u32),
    NatAdd, NatSub, MakeCtor(u32, usize), MatchDispatch(Vec<(u32, Vec<OpCode>)>),
    CallIntrinsic(IntrinsicId, u8), UniqueAlloc, UniqueSetInPlace, UniqueGet, Return,
}

#[derive(Debug, Clone)]
pub struct BytecodeChunk { pub function_name: String, pub code: Vec<OpCode>, pub span: Span }

pub fn compile_function(module: &LirModule, func_idx: usize) -> Result<BytecodeChunk, BackendDiagnostic> {
    let func = &module.functions[func_idx];
    let mut code = Vec::new();
    emit_expr(module, func.body, &mut code)?;
    code.push(OpCode::Return);
    Ok(BytecodeChunk { function_name: func.name.clone(), code, span: func.span })
}

fn emit_expr(m: &LirModule, id: LirId, out: &mut Vec<OpCode>) -> Result<(), BackendDiagnostic> {
    match m.arena.expr(id) {
        LirExpr::Unit => out.push(OpCode::PushUnit),
        LirExpr::NatLit(n) => out.push(OpCode::PushNat(*n)),
        LirExpr::ExactInt(i) => out.push(OpCode::PushInt(*i)),
        LirExpr::ApproxF64 { value, precision, error_bound, backend } => out.push(OpCode::PushApprox(ApproxValue {
            value: *value,
            precision: match precision { PrecisionSpec::Binary64 => RuntimePrecision::Binary64, PrecisionSpec::Binary32 => RuntimePrecision::Binary32, PrecisionSpec::ArbitraryBits(b) => RuntimePrecision::ArbitraryBits(*b) },
            error_bound: *error_bound,
            backend: match backend { NumericBackend::Stage0VmF64 => RuntimeBackend::Stage0VmF64, NumericBackend::CpuSimd => RuntimeBackend::CpuSimd, NumericBackend::GpuKernel => RuntimeBackend::GpuKernel, NumericBackend::ExternalBlas => RuntimeBackend::ExternalBlas },
        })),
        LirExpr::Local(slot) => out.push(OpCode::LoadLocal(*slot)),
        LirExpr::NatAdd(a, b) => { emit_expr(m, *a, out)?; emit_expr(m, *b, out)?; out.push(OpCode::NatAdd); }
        LirExpr::NatSub(a, b) => { emit_expr(m, *a, out)?; emit_expr(m, *b, out)?; out.push(OpCode::NatSub); }
        LirExpr::Ctor { tag, fields } => {
            for &f in fields { emit_expr(m, f, out)?; }
            out.push(OpCode::MakeCtor(*tag, fields.len()));
        }
        LirExpr::Match { scrutinee, branches } => {
            emit_expr(m, *scrutinee, out)?;
            let mut arms = Vec::with_capacity(branches.len());
            for &(tag, rhs) in branches {
                let mut arm = Vec::new();
                emit_expr(m, rhs, &mut arm)?;
                arms.push((tag, arm));
            }
            out.push(OpCode::MatchDispatch(arms));
        }
        LirExpr::IntrinsicCall { id: iid, args } => {
            for &a in args { emit_expr(m, a, out)?; }
            out.push(OpCode::CallIntrinsic(*iid, args.len() as u8));
        }
        LirExpr::UniqueAlloc { len, init } => { emit_expr(m, *len, out)?; emit_expr(m, *init, out)?; out.push(OpCode::UniqueAlloc); }
        LirExpr::UniqueSetInPlace { buf, index, value } => {
            emit_expr(m, *buf, out)?; emit_expr(m, *index, out)?; emit_expr(m, *value, out)?;
            out.push(OpCode::UniqueSetInPlace);
        }
        LirExpr::UniqueGet { buf, index } => { emit_expr(m, *buf, out)?; emit_expr(m, *index, out)?; out.push(OpCode::UniqueGet); }
        LirExpr::Lam { body, .. } => emit_expr(m, *body, out)?,
        LirExpr::App { func, args } => { for &a in args { emit_expr(m, a, out)?; } emit_expr(m, *func, out)?; }
    }
    Ok(())
}

#[derive(Debug, Default)]
pub struct Stage0Vm { pub buffers: UniqueBufferPool }

impl Stage0Vm {
    pub fn execute(&mut self, chunk: &BytecodeChunk, locals: &[RuntimeValue]) -> Result<RuntimeValue, BackendDiagnostic> {
        let mut stack = Vec::new();
        self.exec_ops(&chunk.code, locals, &mut stack, chunk.span)?;
        Ok(stack.pop().unwrap_or(RuntimeValue::Unit))
    }

    fn exec_ops(&mut self, ops: &[OpCode], locals: &[RuntimeValue], stack: &mut Vec<RuntimeValue>, span: Span) -> Result<(), BackendDiagnostic> {
        for op in ops {
            match op {
                OpCode::PushUnit => stack.push(RuntimeValue::Unit),
                OpCode::PushNat(n) => stack.push(RuntimeValue::ExactNat(*n)),
                OpCode::PushInt(i) => stack.push(RuntimeValue::ExactInt(*i)),
                OpCode::PushApprox(v) => stack.push(RuntimeValue::Approx(*v)),
                OpCode::LoadLocal(slot) => stack.push(locals[*slot as usize].clone()),
                OpCode::NatAdd => {
                    let b = map_err(stack.pop().unwrap().as_exact_nat(), span)?;
                    let a = map_err(stack.pop().unwrap().as_exact_nat(), span)?;
                    stack.push(RuntimeValue::ExactNat(a.saturating_add(b)));
                }
                OpCode::NatSub => {
                    let b = map_err(stack.pop().unwrap().as_exact_nat(), span)?;
                    let a = map_err(stack.pop().unwrap().as_exact_nat(), span)?;
                    stack.push(RuntimeValue::ExactNat(a.saturating_sub(b)));
                }
                OpCode::MakeCtor(tag, arity) => {
                    let fields = stack.split_off(stack.len() - arity);
                    stack.push(RuntimeValue::Ctor { tag: *tag, fields });
                }
                OpCode::MatchDispatch(arms) => if let Some(RuntimeValue::Ctor { tag, .. }) = stack.pop() {
                    if let Some((_, arm)) = arms.iter().find(|(t, _)| *t == tag) {
                        self.exec_ops(arm, locals, stack, span)?;
                    }
                },
                OpCode::CallIntrinsic(IntrinsicId(1), 2) => {
                    let b = map_err(stack.pop().unwrap().as_approx(), span)?;
                    let a = map_err(stack.pop().unwrap().as_approx(), span)?;
                    stack.push(RuntimeValue::Approx(a.add(b)));
                }
                OpCode::CallIntrinsic(IntrinsicId(2), 2) => {
                    let b = map_err(stack.pop().unwrap().as_approx(), span)?;
                    let a = map_err(stack.pop().unwrap().as_approx(), span)?;
                    stack.push(RuntimeValue::Approx(a.mul(b)));
                }
                OpCode::CallIntrinsic(id, _) => {
                    return Err(BackendDiagnostic::new(E_UNKNOWN_LOWER_INTRINSIC, span, format!("unsupported @lower intrinsic {}", id.0)));
                }
                OpCode::UniqueAlloc => {
                    let init = map_err(stack.pop().unwrap().as_approx(), span)?;
                    let len = map_err(stack.pop().unwrap().as_exact_nat(), span)? as usize;
                    stack.push(RuntimeValue::UniqueBuf(self.buffers.alloc(len, init.value)));
                }
                OpCode::UniqueSetInPlace => {
                    let val = map_err(stack.pop().unwrap().as_approx(), span)?;
                    let idx = map_err(stack.pop().unwrap().as_exact_nat(), span)? as usize;
                    let h = pop_buf(stack, span)?;
                    map_err(self.buffers.set_in_place(h, idx, val.value), span)?;
                    stack.push(RuntimeValue::UniqueBuf(h));
                }
                OpCode::UniqueGet => {
                    let idx = map_err(stack.pop().unwrap().as_exact_nat(), span)? as usize;
                    let value = map_err(self.buffers.get(pop_buf(stack, span)?, idx), span)?;
                    stack.push(RuntimeValue::Approx(ApproxValue {
                        value, precision: RuntimePrecision::Binary64, error_bound: None, backend: RuntimeBackend::Stage0VmF64,
                    }));
                }
                OpCode::Return => break,
            }
        }
        Ok(())
    }
}

fn pop_buf(stack: &mut Vec<RuntimeValue>, span: Span) -> Result<u32, BackendDiagnostic> {
    match stack.pop() { Some(RuntimeValue::UniqueBuf(h)) => Ok(h), _ => map_err(Err(RuntimeError::TypeMismatch("UniqueBuf")), span) }
}
fn map_err<T>(res: Result<T, RuntimeError>, span: Span) -> Result<T, BackendDiagnostic> {
    res.map_err(|e| BackendDiagnostic::new(E_APPROX_TO_EXACT_COERCION, span, format!("{e:?}")))
}
