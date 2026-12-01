#![forbid(unsafe_code)]
//! Stage 0 computational lowering, explicit erasure, and Bytecode VM for DeduKt.

pub mod diagnostics;
pub mod intrinsics;
pub mod ir;
pub mod lower;
pub mod vm;
