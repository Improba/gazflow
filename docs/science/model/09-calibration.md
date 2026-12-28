# Steady-state calibration at multiple time instants

The v2 kernel estimates absolute roughness `ε` in meters or hydraulic efficiency `η` (dimensionless) for named pipe groups. All pipes within a group share the parameter. Efficiency affects friction according to `λ_eff = λ / η²`. The caller declares the groups, their strictly positive bounds, and initial values. Optimization uses `z = ln(θ)` and preserves the corresponding bounds in logarithmic form. A pipe can belong to at most one group per parameter type.

A single pipe may carry both a roughness group and an efficiency group. Calibration accepts this but issues a warning. On a pipe, `∂ ln λ_eff / ∂ ln η = −2` is constant everywhere, while `∂ ln λ / ∂ ln ε` varies only slightly with Reynolds number in the Colebrook–White equation. Only the effective friction `λ/η²` is then well determined. The two calibrated values are not identifiable separately, even if the numerical rank is complete.

## Measurements and objective

Each measurement contains the node or component identifier, the quantity, the value, the unit, the standard deviation in that unit, and an RFC 3339 timestamp. The timestamp must exactly match a declared boundary condition state. Two entries with different hour offsets referring to the same instant are equivalent. Each rejected line retains its original number, identifier, provided timestamp, and rejection reason. Accepted measurements remain traceable by line in the residuals.

Pressures are expressed in Pa or bar, with an absolute or relative base declared. For a relative pressure, the absolute atmospheric pressure is mandatory. This pressure is added to the converted value. The standard deviation undergoes only a unit change. The flow rate follows the direction of the component `from → to`. An observation in normal m³/s provides the reference temperature and absolute pressure. The density of the declared mixture at this state converts the value and the standard deviation into kg/s. The direct EOS evaluates the density at reference, including if the hydraulic solver uses a table.

At each evaluation, the kernel simultaneously solves the parameter calibration over all usable time points, with a steady-state state independent per time point. For line \(i\), the prediction \(h_i\), the observation \(y_i\), and its standard deviation \(\sigma_i\) are expressed in the same SI unit:

\[ r_i(z)=\frac{h_i(z)-y_i}{\sigma_i},\qquad \Phi(z)=\tfrac{12}{\sum_i} \, r_i(z)^{2}. \]

The report presents, for each quantity, the number of measurements, bias, and RMSE in Pa or kg/s, as well as normalized residual RMSE. The bias is the mean of "predicted minus observed": it is positive when the model overestimates the quantity. The objective combines pressures and flows via \(\Phi\). Dimensional statistics remain separate.

The report also publishes the global goodness-of-fit test: \(\chi^2=\sum_i r_i^2=2\Phi\) at the last evaluated point, the degrees of freedom \(\nu=n-p\) (admitted lines minus parameter groups), and the probability \(P(\chi^2_\nu>\chi^2)\), computed using the regularized incomplete gamma function (Press et al., *Numerical Recipes*, § 6.2). For \(\nu=0\), the probability is omitted. When \(p<0{,}01\), a warning indicates that the model or declared standard deviations are inconsistent with the residuals. The published intervals are then likely too narrow by a factor close to \(\sqrt{\chi^2/\nu}\) (Birge factor; GUM, JCGM 100). The kernel does not rescale the covariance. The test assumes independent, Gaussian errors and a nearly linear model near the optimum.

## Sensitivities and termination

At a given instant, the discrete equations of the core are written as \(F(x,z)=0\), where \(x\) contains normalized pressures, flow rates, and the unknowns at stations. At the converged steady-state point, automatic differentiation evaluates the derivative of each pipe law with respect to the logarithm of its parameter. The same sparse steady-state Jacobian is factored once to solve all columns:

\[ F_x\,\frac{\partial x}{\partial z}=-F_z. \]

The derivatives of measurements include reconstruction of flow rates after contraction, scaling conversions, and declared standard deviations. The Levenberg–Marquardt step uses a thin SVD of this weighted observation Jacobian. The projected gradient controls stationarity within bounds. The ratio of an interrupted fit preserves the last evaluated point and its diagnosis, if available.

Sensitivities describe the local hydraulic mode equations. A mode change may cause a slope discontinuity. A physical pressure reference is required at each instant. Calibration applies to steady state, isothermal, homogeneous composition states, with conditions and mixture provided by the caller. A direct non-ideal closure requiring thermal derivatives of an operating station or a Cv valve is rejected. A consistent table with the direct EOS enables evaluation of the derivative of its interpolant within its domain.

## Rank and intervals

The numerical rank counts the singular values of the weighted Jacobian exceeding `ε_machine × max(nombre de mesures, nombre de paramètres) × s_max`. Conditioning `s_max/s_min` is reported when all directions are identifiable. A high conditioning indicates that small measurement variations can strongly shift certain parameters. However, this number depends on the relative scale of the columns. The report therefore also provides the conditioning after normalizing each column of the weighted Jacobian (`scaled_condition_number`). Beyond 30, a warning signals nearly collinear parameters. This threshold is the condition number of Belsley, Kuh and Welsch (*Regression Diagnostics*, 1980, ch. 3), beyond which near-dependence is strong. Example from study audit: a pipe of 0.6 m, `ε = 1,5 × 10⁻⁴ m`, two regimes at Re = 5 × 10⁶ and 10⁷, an uncertainty equivalent to 1 % on `ln λ`, roughness and efficiency jointly fixed. The raw conditioning is 695, below the commonly cited threshold of 10³. The normalized conditioning is 137. Factors reaching 95 % attain ×117 on `ε` and ×1.61 on `η`. Near an interior optimum, if errors are independent, centered, approximately Gaussian, and with known variances \(\sigma_i^2\), linearization yields:

\[ \Sigma_z=V\,\operatorname{diag}(1/s_i^2)\,V^\top,\qquad \Sigma_\theta=\operatorname{diag}(\theta)\,\Sigma_z\,\operatorname{diag}(\theta). \]

The variances are set by declared metrology. The physical covariance follows the order of parameters and is expressed in the products of their units. The marginal 95% intervals are obtained by exponentiating $z_j\pm1{,}95996\sqrt{(\Sigma_z)_{jj}}$. They are local and sensitive to linearization, measurement biases, and closure errors. An interval exceeding the declared bounds of the group is truncated at these bounds, with a warning. The published covariance remains that of linearization, untruncated. The calibrated values do not change. A truncation signals that linearization no longer describes the uncertainty. A credibility interval based on a likelihood profile (Bates and Watts, *Nonlinear Regression Analysis*, ch. 6) would then be more accurate. It is not implemented. Cases of deficient rank, active bounds, or non-converged adjustment display a diagnostic and omit intervals and covariance. The report also omits these if the uncertainty calculation exceeds representable numerical values. [Quantiles of the normal distribution, NIST/SEMATECH](https://www.itl.nist.gov/div898/handbook/eda/section3/eda3671.htm).

## Non-converged adjustment

Only a status adjustment `completed` publishes `estimates`. For `not_converged` and `ill_posed`, the response includes the status, the reason, warnings, and rejected lines, but no field `estimates`. If the calculation has produced a final iteration, it is published under the explicit name `last_iterate` (same form as `estimates`, without interval), reserved for diagnostics: it is never a result. In the kernel, `CalibrationResult.estimates` is then empty and `last_iterate` is populated.

## Validation

The twin experiment uses two parallel pipes, three states, and six observations, with a declared methane mixture, ideal gas EOS, Colebrook–White friction, and fixed noise. The standard deviations are 300 Pa and 0.05 kg/s. Added pressure errors are +40, −95, and +55 Pa, and flow rate errors are +0.015, −0.024, and +0.009 kg/s. Measurements include relative pressures and a flow rate referenced to explicit values of 100 000 Pa and 288.15 K.

| Group | True roughness (m) | Estimate (m) | 95% marginal interval (m) |
|---|---:|---:|---:|
| Left pipe | 0.00015000 | 0.00015004 | [0.00014834 to 0.00015176] |
| Right pipe | 0.00070000 | 0.00069986 | [0.00069237 to 0.00070742] |

The rank is 2 out of 2 and the conditioning is 1.5594. The global test yields $\chi^2=0{,}502$ for 4 degrees of freedom, giving $p=0{,}973$, without warning. With declared standard deviations ten times too small, the estimates remain unchanged, $\chi^2$ becomes 50.2 and $p=3{,}3\times10^{--10}$. The ratio then issues a warning. The dimensional RMSE values are 67.44 Pa and 0.01709 kg/s. Four lines added to the dataset are rejected due to missing unit, unknown time instant, zero standard deviation, or missing atmospheric reference. The replayed sentinel with a single measurement yields a rank of 1 out of 2. An analytical test with a horizontal pipe and two known operating regimes confirms a performance of 0.86 and behavior under an upper bound set at 0.80.

The audit case involving roughness and performance on the same pipe reproduces a raw conditioning of 694.6 and a normalized conditioning of 137.0, followed by three warnings: pipe doubly parameterized, quasi-colinearity, and interval truncation at endpoints. The two calibrated values remain equal to their true values.

The Rust `calibration_l10` target contains these four tests, one of which is not converged (no published estimates). The fields `scaled_condition_number`, `chi_square`, `degrees_of_freedom`, and `chi_square_p_value` exist within `CalibrationResult` of the kernel. The API v2 response does not yet include them. Starting from the root of the repository, launch `./scripts/validation.sh rapide` to include them in the fast Docker CI pipeline.
