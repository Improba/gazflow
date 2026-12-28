> English translation. [Original evidence file](precision.md) preserved verbatim.

# R10 · Numerical counter-test

The first calculation with a relative convergence of 10⁻⁸ delivered the twelve expected reference cases. Twelve rejection pressures in N-1 deviate from the reference by more than 0.01 Pa, with a maximum of 0.023543 Pa.

The second run `r10_precise` sets the only relative convergence of the solution to 10⁻¹¹ for the twelve cases. It preserves the step size, friction laws, naming controls, continuity at 10⁻¹², the 80-iteration limit, and all [initial criteria](criteria.en.md). The objective is to distinguish a solution error from a persistent model error. Each pressure must agree to 0.01 Pa, including for rejections. A convergence failure invalidates the counter-test. The first verdict is preserved independently of the result.
