# **DeduKt — Patch Workflow & Engineering Guidelines**

Official engineering specifications, contributor protocols, and patch lifecycles for all DeduKt development teams.

# **1\. The Patch-Only Development Model**

DeduKt enforces a strict patch-queue workflow to guarantee that `src/` remains a clean, auditable, and fully reproducible reference of validated code at all times.

* **Clean Shared Source:** Teams NEVER modify `src/` directly in the shared drive or master branch.  
* **Unified Standard:** Every deliverable is submitted as one or more standard Git `.patch` files using the unified diff format (generated via `git diff` or `git format-patch`).  
* **Atomic Decomposition:** A single high-level task (e.g., `T001`) must be broken into multiple small, atomic patches. Each patch represents one logical commit (typically 50–300 lines of focused change) that compiles and passes all test suites on its own.

# **2\. Patch Naming & Submission Lifecycle**

## **2.1 Candidate Submission (Team Folder)**

Teams place candidate patches into their dedicated task directories in `tasks/team-x/` using the strict draft naming format:

`draft-<task-id>-<part>-<short-slug>.patch`

* *Example 1:* `draft-T002-01-core-ast-types.patch`  
* *Example 2:* `draft-T002-02-arena-allocator.patch`

Every candidate patch must be submitted alongside a companion metadata header block or metadata file specifying the following attributes:

| Field Key | Value Type | Description | Example |
| :---- | :---- | :---- | :---- |
| `task` | String | Unique Task Identifier | `T002` |
| `team` | String | Assigned Team Identifier | `team-b` |
| `author` | String | Name/Team and Email | `Team B <team-b@dedukt.local>` |
| `message` | String | Conventional Commit Message Format | `kernel: define minimal core AST` |

## **2.2 Validation & Promotion (Project Lead)**

Once reviewed and validated by the Project Lead, candidate patches undergo formal integration into the core repository:

1. **Global Sequence Assignment:** The patch is assigned the next global 4-digit sequence number (`0001`, `0002`, ...) and moved to the root `patches/` directory with the standard promoted format: `<NNNN>-<team>-<task-id>-<short-slug>.patch`  
2. **Metadata Audit Logging:** An entry is formally appended to `patches/patchcomments.yaml`:

```
  - file: "0001-team-b-T001-init-core-ast.patch"
    task: "T001"
    team: "team-b"
    date: "2026-11-30T19:00:00Z"
    author: "Team B <team-b@dedukt.local>"
    validated_by: "leader"
    message: "kernel: define minimal dependent core AST and arena allocator"
```

3. **Applying Patches to Source:** The main `src/` directory is updated exclusively via `./scripts/apply-patches.sh` using the following execution flags:

| Command Flag | Operation & Scope |
| :---- | :---- |
| `./scripts/apply-patches.sh --dry-run` | Verifies every pending patch applies cleanly via `git apply --check` without modifying source. |
| `./scripts/apply-patches.sh --step` | Interactive step-by-step patch application for granular manual validation. |
| `./scripts/apply-patches.sh --up-to <filename>` | Replays and applies sequence up to a specific designated patch file. |
| `./scripts/apply-patches.sh --commit` | Applies and commits into `src/` with exact historical author, message, and timestamp. |

# **3\. Conventional Commit Scopes**

All patch messages must adhere to the Conventional Commits specification. Use exactly one of the designated domain scopes listed below:

| Scope | Subsystem Domain | Responsible Unit | Description |
| :---- | :---- | :---- | :---- |
| `workspace` | Project Infrastructure | Shared / Lead | Cargo workspace configuration, build scripts, CI pipeline, repo scaffolding. |
| `syntax` | Frontend Parser | Team A | Lexer, parser, Concrete Syntax Tree (CST), code formatter. |
| `lsp` | Tooling & IDE | Team A | Language Server Protocol implementation, real-time diagnostics, editor extensions. |
| `kernel` | Trusted Core Engine | Team B | Trusted proof kernel, Normalization by Evaluation (NbE) evaluator, Core IR. |
| `elab` | Type System | Team B | Elaborator, type inference algorithm, unification engine, SMT solver bridge. |
| `stdlib` | Standard Library | Team C | DeduKt standard library core modules, primitives, and prelude definitions. |
| `backend` | Code Generation | Team D | Proof erasure pipeline, linear logic lowering, bytecode VM, MLIR/LLVM codegen. |
| `runtime` | Execution Engine | Team D | Memory manager/allocator, C-ABI FFI layer, Apache Arrow & BLAS bindings. |

# **4\. Engineering & Coding Standards (Stage 0 — Rust)**

* **Rust Toolchain & Quality Gates:** Built using Rust 2021 edition (or 2024 upon formal toolchain stabilization). All code must be warning-free under clippy (`cargo clippy -- -D warnings`) and fully formatted via rustfmt (`cargo fmt --check`).  
* **TCB Discipline (Team B Kernel):** The `dedukt-kernel` crate represents the Trusted Computing Base. It **MUST** have zero external dependencies beyond `std` (or a single audited arena crate if explicitly authorized by an Architecture Decision Record). Absolutely no `unsafe` code is permitted in `dedukt-kernel`. Every soundness-critical invariant must possess robust unit tests, including mandatory negative (ill-typed / invalid proof) test cases.  
* **Arena Allocation Pattern:** AST, CST, and Core IR nodes must utilize index-based arena handles (e.g., `TermId(u32)`, `NodeId(u32)`) rather than traditional `Box`/`Rc`/`Arc` pointer trees. This maximizes CPU cache locality, simplifies lifetime management, and prevents heap fragmentation.  
* **Configuration & Serialization Format:** All structured configuration files, IR dumps, and diagnostic schemas must use JSON format exclusively. TOML is forbidden except where strictly mandated by `Cargo.toml`.  
* **Error Diagnostics:** Every compiler diagnostic must contain a source `Span` (file ID, byte offset start/end) and a structured error code:  
  * `E0101` – `E0199`: Syntax & Lexical Errors  
  * `E0201` – `E0299`: Type Checking & Elaboration Failures  
  * `E0301` – `E0399`: Linearity & Proof Erasure Violations  
* **Testing Requirements:** Every patch adding logic must incorporate corresponding unit tests within the same patch file (or an immediate follow-up patch inside the same task sequence). Negative test cases (invalid syntax parsing, rejected logical proofs, linear use-after-move violations) are mandatory.

# **5\. Cross-Team Change Protocol**

To maintain modularity across crate boundaries, teams must strictly follow the cross-team modification process:

1. **ADR Proposal Required:** If a team needs to modify a shared contract (such as the CST structure, Core IR definitions, or `@lower` intrinsic function signatures), they **MUST** first draft and propose an update to the relevant Architecture Decision Record (ADR) in `architecture/`.  
2. **Review & Consensus:** The proposed ADR update must be reviewed and signed off by the impacted team leads and the Project Lead prior to submitting code patches.  
3. **Rejection Gate:** Any patch that silently modifies or breaks another team's crate boundary without an approved ADR will be rejected immediately at the validation gate.

