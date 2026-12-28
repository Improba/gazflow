# Automatic derivation of elements

The core evaluates element equations using `f64`, `Dual<N>`, or `Dual2<N>`. `N` is the number of local variables of the element. `Dual<N>` stores the `N` first-order derivatives and `Dual2<N>` adds a dense Hessian of `N × N` doubles. Derivatives are indexed in the order of the initialized variables with `variable(valeur, indice)`. An evaluation returns the value and all requested derivatives. Scalar storage and derivative computation use statically sized arrays, without heap allocation. [Implementation and analytical tests](../../../back/crates/gazflow-core/src/real.rs#L527)

## Choice for Rust 1.88

`num-dual` provides `DualSVec` and `Dual2SVec` for static gradient and Hessian computation. Their storage with fixed dimensions meets local needs. Version 0.15.1 requires Rust 1.89 and vector types go through the `nalgebra` feature. Version 0.13.x is an option, subject to freezing and full dependency resolution verification with Rust 1.88. Version 0.13.7 already introduced a trait for statically sized types, and version 0.14.0 raised the minimum required Rust version to 1.89. [Vector types in num-dual](https://docs.rs/num-dual/latest/num_dual/) [Manifest 0.15.1](https://raw.githubusercontent.com/itt-ustutt/num-dual/v0.15.1/Cargo.toml) [Version 0.13.7](https://github.com/itt-ustutt/num-dual/releases/tag/v0.13.7) [Version 0.14.0](https://github.com/itt-ustutt/num-dual/releases/tag/v0.14.0)

The lot L1 retains arithmetic in Rust arrays, without new dependency. The first-order operation incurs a cost proportional to `N` in both space and time per scalar operation. The second-order operation incurs a cost proportional to `N²` in both space and time. The interest lies in deriving a complete local expression in a single pass, then reporting its contributions into the global system. The test instruments the allocator with only its binary and measures zero allocation during an evaluation involving twelve variables, including injection of an external function. [Allocation test](../../../back/crates/gazflow-core/tests/ad_no_alloc.rs#L44)

## Equations and constraints

`Element<N, E, C>` declares `residual` for the `E` equations of the simulation and `constraints` for the `C` lines of the NLP formulation. Constraints carry an equality expression, a non-negative expression, or a complementary pair. An element with an empty form selects a null size for that form. [Generic contract and test](../../../back/crates/gazflow-core/src/elements.rs)

For the semi-smooth Newton, `Real::min` and `Real::max` select the branch based on the value and retain the first operand in case of equality. `Real::project` propagates the derivative of the active bound outward and that of the input inward, inclusive of bounds. The derivative reported at corner points is that of this branch. It is interpreted according to the semi-smooth solver convention. Smooth primitives propagate derivatives over their domain of definition. [Branch test](../../../back/crates/gazflow-core/src/real.rs#L616)

## Injection of an external function

`lift` receives the value of `F` at the primary arguments `a(x)`, its first partial derivatives, and the complete matrix of its second partial derivatives in argument order. For an external EOS, the values and derivatives must correspond to the same state. Noting `J_a` as the Jacobian of the arguments and `H_{a_k}` as their Hessians, the applied rules are

```text
∇(F ∘ a) = J_aᵀ ∇F
H(F ∘ a) = J_aᵀ H_F J_a + Σ_k (∂F/∂a_k) H_{a_k}
```

The reference uses two nonlinear arguments and an external function with a nonzero mixed second partial derivative. The expected Hessian is computed by differentiating the polynomial expression, with contributions from both terms of the chain rule. [Composition test](../../../back/crates/gazflow-core/src/real.rs#L560)
