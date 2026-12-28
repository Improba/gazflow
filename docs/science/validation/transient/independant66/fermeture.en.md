> English translation. [Original evidence file](fermeture.md) preserved verbatim.

# Delayed valve closure after a pressure threshold crossing at a node

This supplement was defined before the first valve test and after the first Y-junction test without a valve. Use the same [network](protocole.en.md) with an open ideal valve immediately downstream of the source. When pressure at the bifurcation first rises above 3,000,531.25 Pa, command closure with a delay of 1.5 s. The threshold crossing falls halfway between two times on the 125 ms grid. It provides an independent reference for the trigger time. The exact pressure on the rising ramp is 3,000,000 + 500 (t − 6) Pa. The crossing therefore occurs at 7.0625 s and ideal closure at 8.5625 s.

On the 12.5 m mesh, use TR-BDF2 with Euler restarts and standard Newton settings. For step caps of 250 then 125 ms, set the timing tolerance equal to the cap and the minimum step to half the cap. Use `PostJump` to cap steps at this minimum for the first second and for the second following actual closure. Also run a test with a 125 ms cap and a timing tolerance of 10 ms, below the minimum step. Expect an explicitly unresolved interval only in this test.

For each trajectory, check step bounds, the maximum ratio of two between successive step sizes, the return to larger steps after each window, the prescribed times of 2, 4, 6, 8 and 21 s and the action time. Require a single trigger, the exact delay, negative flow before closure and zero flow afterward to within 10⁻⁸ kg/s, per-step and cumulative mass balance within 10⁻⁷ kg, and reversal at the junction between 9 and 12 s. Distinguish the declared numerical tolerance from the timing difference relative to the reference.

For actual closure at time f between 8 and 10 s, the exact inventory after closure is M₀ + Q (11 − f), with Q = 1 000 π/(4 c) kg/s. The reference is the integral of flow before any reflected wave reaches the source. Target an error of 0.001 kg relative to the inventory at the actual closure time. Report the difference from the ideal closure separately. Retain out-of-tolerance differences without changing the thresholds.
