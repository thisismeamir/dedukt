# **DeduKt Language Specification v0.1**

## **Version 0.1 • Core Architecture & Syntax Specification**

# **1\. Design Philosophy**

1. **Symbolic from Day 1:** There is no wrapper type like `Sym<T>`. Every value is a term; a free symbol `sym x: Real` has type `Real` directly. Evaluation is term normalization.  
2. **Tiny Trusted Core, Rich Stdlib:** The trusted kernel implements only dependent type theory, inductive types, term reflection, and a minimal `@lower` boundary. All math (`Nat`, `Int`, `Real`, `Complex`, `Poly`, `Tensor`, `DataFrame`, calculus, symbolic search algorithms) lives in `stdlib`.  
3. **Kotlin-Inspired Ergonomics:** Expression-oriented syntax (`val`, `sym`, `fun`, `when`, `sealed`, trailing lambdas, `name: Type` annotations) with optional Unicode mathematical notation (pure ASCII is always valid).  
4. **Zero-Cost Rigor:** Proofs and dependent indices are erased at compile time (`erased`), and `unique` linear types compile pure functional algorithms into zero-allocation in-place mutations.

# **2\. Core vs. Stdlib Boundary**

| Component / Layer | Category | Feature & Domain Description | Architectural Scope |
| :---- | :---- | :---- | :---- |
| **Universes** | Core | `Prop` (proof-irrelevant propositions) and `Type` / `Type(u)` (computational types) | Trusted Kernel |
| **Dependent Pi-Types** | Core | Dependent function types: `(x: A) -> B(x)` | Trusted Kernel |
| **Dependent Sigma-Types** | Core | Dependent pair types: `(x: A, B(x))` | Trusted Kernel |
| **Equality System** | Core | Propositional equality (`a == b`) and reflexivity (`refl`) | Trusted Kernel |
| **Data Structures** | Core | Inductive types (`sealed`) and structural pattern matching (`when`) | Trusted Kernel |
| **Usage Annotations** | Core | Quantity tracking: `erased` (0-use), `unique` (1-use linear), unrestricted (default) | Trusted Kernel |
| **Metaprogramming** | Core | Term reflection primitives: `quote`, `Term<T>`, `Var<T>`, `reflect` | Trusted Kernel |
| **Foreign Interface** | Core | Low-level execution boundaries: `@intrinsic`, `@lower` | Trusted Kernel |
| **Numbers & Algebra** | Stdlib | `Nat`, `Int`, `Rational`, `Real`, `Complex`, `Float64`, `Interval`, `Poly` | Unprivileged Library |
| **Dimensional Analysis** | Stdlib | Unit tracking and checks (e.g., `Float64[m/s^2]`, `Float64[GeV]`) | Unprivileged Library |
| **Symbolic Search** | Stdlib | `Search<T>` backtracking effect, unification engine, and `Certified<T>` wrappers | Unprivileged Library |
| **Symbolic Calculus** | Stdlib | Derivative engines (`diff`), integration (`integrate`), and Gröbner bases | Unprivileged Library |
| **Equation Solvers** | Stdlib | Parameter case-splitting and symbolic term normalization engines | Unprivileged Library |
| **Numerics & Data** | Stdlib | `Vec<n, T>`, `Matrix<m, n, T>`, `Tensor`, and Arrow-backed `DataFrame` pipelines | Unprivileged Library |
| **Uncertainty & AD** | Stdlib | `Measurement` (`±` error propagation) and Automatic Differentiation | Unprivileged Library |

# **3\. Surface Syntax Reference (v0.1)**

## **3.1 Bindings & Free Symbols**

```
val a: Int = 42                 // Bound term
sym x, y: Real                  // Free symbolic variables of type Real
sym n: Nat where { n > 0 }      // Refined free symbol
val f = sin(x)^2 + cos(x)^2     // Type is Real, not Sym<Real>
val v = f[x := 0]               // Native substitution
val held = hold { (x + 1)^2 }   // Deferred normalization
```

## **3.2 Dependent Types, Refinements & Units**

```
typealias NonZeroReal = Real where { it != 0 }
val c: Float64[m/s] = 299_792_458.0

fun matMul<m: Nat, k: Nat, n: Nat>(
    a: Matrix<m, k, Float64>,
    b: Matrix<k, n, Float64>
): Matrix<m, n, Float64>
```

## **3.3 Theorems, Proofs & Proof Erasure**

```
theorem addComm(a: Nat, b: Nat): (a + b == b + a) = proof {
    induction(a) {
        base -> refl
        step(k, ih) -> rewrite(ih)
    }
}

fun safeDiv(n: Float64, d: Float64, erased h: d != 0.0): Float64 = n / d
```

* `erased` parameters exist only during type-checking and are completely stripped before code generation.  
* `rule` declarations register proof-carrying rewrites backed by a verified theorem.

## **3.4 Linear Types (`unique`) for In-Place Numerics**

```
fun axpy<n: Nat>(
    a: Float64,
    x: Vec<n, Float64>,
    unique y: Vec<n, Float64>
): unique Vec<n, Float64>
```

* A `unique` value has exactly one live reference; the backend lowers updates to in-place memory mutation with zero allocations while preserving pure mathematical semantics for the proof kernel.

## **3.5 Algorithmic Symbolic Computation (Reflection & Search)**

Symbolic algorithms are ordinary DeduKt functions operating over reflected `Term<T>` trees using `when` pattern matching, branching, backtracking (`Search`), and proof certificates (`Certified<T>`):

```
fun integrate(expr: Term<Real>, x: Var<Real>): Search<Certified<Term<Real>>> = search {
    when (expr) {
        isFreeOf(x) -> yield(certify(expr * x) { constIntegralProof(expr, x) })
        Add(a, b) -> {
            val ia = integrate(a, x).bind()
            val ib = integrate(b, x).bind()
            yield(certify(ia.term + ib.term) { addIntegralProof(ia.proof, ib.proof) })
        }
        Mul(f, g) -> either(
            { tryUSubstitution(f, g, x) },
            { tryIntegrationByParts(f, g, x) }
        )
        else -> fail()
    }
}
```

Because the result is `Certified<T>`, the search algorithm itself does not need to be trusted—only the final proof certificate is checked by the tiny kernel.

## **3.6 Gradual Verification Modes**

* **Exploratory Mode (REPL/Notebook):** Missing proofs (`assume` / `sorry`) are permitted as explicit tracked obligations or runtime assertions so users can explore data and derivations freely.  
* **Certified Mode (Libraries/AOT Build):** Compiler rejects any unproven obligations, non-terminating proofs, or unchecked assumptions.

# **4\. Lexical & Operator Conventions**

* **Keywords:** `val`, `sym`, `fun`, `theorem`, `proof`, `rule`, `sealed`, `when`, `where`, `erased`, `unique`, `hold`, `typealias`, `if`, `else`, `for`, `in`, `return`, `import`, `module`.  
* **Comments:** `//` line comments, `/* ... */` nestable block comments, `///` doc comments.  
* **Unicode Aliases (Optional):**

| Unicode | ASCII Equivalent | Usage Context |
| :---- | :---- | :---- |
| `∀` | `forall` | Universal Quantification |
| `→` | `->` | Function Type / Implication |
| `≠` | `!=` | Inequality |
| `≤` | `<=` | Less Than or Equal |
| `≥` | `>=` | Greater Than or Equal |
| `±` | `+/-` | Uncertainty / Plus-Minus |
| `∈` | `in` | Set / Type Membership |

