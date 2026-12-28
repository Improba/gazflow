# Time step enforcement before a break

The controller retains the locally proposed time step if the remainder can contain an integer number of steps between the projected floor and the study ceiling. If this initial division leaves an impossible remainder within these bounds, it searches for another division before advancing. The calculation of the floor at each state, the ceiling, the ratio limits, and acceptance controls remains unchanged from the study. This change applies only to the imposed time steps.

## Division and range

For a first authorized time step `x` and a second step `n` equal to `h` in the remainder, the duration must satisfy `T = x + n h`. The values of `x` and `h` must lie within their available intervals, and `x/R ≤ h ≤ R x` must match the connection with the first step. For a given integer `n`, these inequalities bound `x`. Their intersection yields a concrete division. The bounds of the total increase with the achievable values of `x` and `h`. The smallest `n` to be tried is directly derived from the upper bound, followed by verification of the lower bound and the connection. The new states recheck their own floor.

A necessary condition for fulfilling a remainder `S` with time steps bounded by `L` and `U` at fixed parameters is `ceil(S/U) ≤ floor(S/L)`. Time steps of equal duration yield a realization when this condition is satisfied, provided the ratio with the previous step is respected. For remainder 4,152900686 observed at 500 m, a step exceeds the ceiling of 4 s and two steps require at least 4,407735164 s. At 125 m and a ceiling of 1 s, the remainder before the delayed command is 1,10193379088858 s at 112 s. Two calculated floors using floating margin yield 1,10193379088863 s. For the short front, the last remainder of 0,505766552 s also lies between an upper ceiling of 0.3125 s and two lower floors of 0,550966895 s.

An interval with bounds that change at the next state, with another restart method or with a new Newton failure, may require a new subdivision. If the projection provides no regular subdivision, the controller retains its local decision and its checks on actually solved states. It can always signal an explicit stop if no new step is acceptable.

## Verification

The acceptance test B14 preserves the configurations of counterexamples and their initial prefixes. Two unit tests verify the anticipated subdivision of 8,152900686 s into three admissible steps, the maintenance of an already possible subdivision, and the arithmetic proof of a remainder incompatible with its bounds. References C4 and C5 retain their schedules, model revisions, and tolerances.

At 500 m and a ceiling of 4 s, the active train calculation reaches 180 s. The last segment starts at 171,722099314 s and spans three steps of 2,759300229 s. At 125 m and a ceiling of 1 s, the controller subdivides the remaining 2,101933791 s at 111 s into three steps of 0,700644597 s, then applies the command at 113,101933791 s. This trajectory reaches 180 s with 28 kg/s actually observed after the maneuver. The crossing duration retains its width of 0,550966895 s and its unresolved status. The trajectory at 62.5 m now reaches 180 s with a crossing of 0,275483448 s. The two acoustic fronts reach 6.25 s and retain respectively one and five Euler restart steps.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-core --lib transient::step_control
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-core --test transient_station --test transient_mode_hysteresis \
  --test transient_controlled_devices --test transient_events --test transient_restart
```
