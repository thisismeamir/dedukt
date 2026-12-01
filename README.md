# **DeduKt — Project Index & Directory Map**

Master Repository Onboarding & Architecture Navigation Index for `dedukt-lang`

# **1\. Mission & Core Identity**

**DeduKt** is a dual-mode (interactive REPL/interpreter \+ AOT compiled) programming language designed from day one for unified symbolic reasoning, formal verification, and high-performance computation.

## **Key Pillars**

* **First-Class Symbolic Computation:** Algorithmic discipline built directly into the language design rather than bolted-on rewrite rules.  
* **Auditable Verification:** Formal theorem proving backed by a minimal, independent, and strictly isolated dependent type kernel (TCB).  
* **High-Performance Execution:** Numerical computing and enterprise data analysis powered by zero-cost proof erasure, linear (`unique`) memory semantics, and LLVM/MLIR lowering pipelines.  
* **Modern Pragmatism:** Ergonomic, expression-oriented surface syntax heavily inspired by Kotlin.

## **Implementation Strategy**

Development follows a two-stage bootstrap model:

1. **Stage 0:** A robust bootstrap compiler written in Rust, incorporating a tiny, standalone proof kernel.  
2. **Stage 1:** A self-hosted compiler and toolkit written natively in DeduKt.

# **2\. Directory Map**

The following index outlines the canonical directory hierarchy of the `dedukt-lang` repository, specifying structural roles and team assignments across all subsystems:

| Path | Primary Owner | Description & Operational Scope |
| :---- | :---- | :---- |
| `src/` | Project Lead / Core | Authoritative, validated codebase. **Never edited directly by engineering teams.** Updated exclusively by applying validated `.patch` files from `patches/`. |
| `tasks/team-a/` | Team A (Frontend) | Task specifications and candidate `.patch` drafts for Surface Syntax, Parser, Lexer, LSP, and IDE Extensions. |
| `tasks/team-b/` | Team B (Kernel) | Task specifications and candidate `.patch` drafts for the Tiny Proof Kernel, Type Checker, and Elaborator. |
| `tasks/team-c/` | Team C (Stdlib) | Task specifications and candidate `.patch` drafts for Standard Library development (Math, Symbolic Algorithms, DataFrames). |
| `tasks/team-d/` | Team D (Backend) | Task specifications and candidate `.patch` drafts for Proof Erasure, Runtime System, VM Interpreter, and MLIR/LLVM Code Generation. |
| `architecture/` | Architecture Council | Architecture Decision Records (ADRs), System Interoperability Specs, and formal IR interface contracts between subsystems. |
| `docs/` | All Teams | Language specifications, patch integration workflows, developer guides, and API reference documentation. |
| `patches/` | Release Automation | Sequential, numbered Git `.patch` files and `patchcomments.yaml` (the canonical commit ledger). |
| `scripts/` | Tooling & Infrastructure | Repository management tooling, including `apply-patches.sh` for deterministic, reproducible patch application. |

# **3\. Mandatory Reading Order**

Before writing code or submitting candidate patch files, every contributor must complete the following onboarding reading sequence:

1. `docs/CONTRIBUTING - Patch Workflow & Engineering Guidelines`  
   * Explains how to structure atomic `.patch` submissions, adhere to Rust and DeduKt coding standards, and execute validation suites locally.  
2. `docs/DeduKt Language Specification v0.1`  
   * Covers surface syntax definitions, symbolic-first semantics, dependent type constraints, and the strict Core vs. Stdlib boundary.  
3. `architecture/ADR-0001 - System Architecture, Core IR & Team Contracts`  
   * Defines the Stage 0 Cargo workspace layout, CST/Core IR/Lowered IR data contracts, and Trusted Computing Base (TCB) isolation rules.  
4. `tasks/Task Specification Template & Wave 1 Plan`  
   * Outlines task assignment procedures, decomposition into sub-patches, and patch verification requirements.

# **4\. Quick-Start Workflow Summary**

Contributions to `dedukt-lang` follow an isolated, patch-driven workflow to preserve core kernel integrity:

1. **Task Selection:** Claim an assigned task specification inside your team's designated directory (`tasks/team-x/`).  
2. **Contract Review:** Study the relevant ADR interface contracts and language specification sections prior to implementation.  
3. **Local Implementation:** Implement changes in small, logical, atomic commits against the current `src/` state inside a local feature branch.  
4. **Patch Generation:** Format each commit into a standard Git unified diff (`.patch`) file placed in `tasks/team-x/`, accompanied by proposed metadata (commit header, author info, task ID).  
5. **Review & Integration:** The Project Lead reviews the submission, assigns a global sequential index (`NNNN`), moves approved files to `patches/`, updates `patches/patchcomments.yaml`, and advances `src/` state via `./scripts/apply-patches.sh --commit`.

