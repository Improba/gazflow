# Turbo-compressor behavior at the audited commit

Two sentinel checks on `45037d4` reproduce the observations A-M14 and A-M15. For the same adiabatic head of 80 kJ/kg, the historical motor yields a pressure ratio of 1.561107 at an efficiency of 0.85 and of 1.681109 at an efficiency of 1. The pressure ratio associated with a given isentropic head must remain identical when only the efficiency changes. Efficiency affects both the output power and the actual compressor discharge temperature. [Pfetsch et al., §2.3](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=7)

Two measurements at speeds of 4,000 and 6,000 rpm also bound a small test map. At 5,000 rpm, the historical motor returns a choking limit that is absent. The sentinel requires a finite choking limit at this internal speed.

To reproduce both failures, use a copy of the audited commit and the [sensor patch](45037d4.patch).

```sh
git apply /chemin/vers/45037d4.patch
docker compose run --rm --no-deps -T back cargo test --locked --lib test_audit_l5b_ -- --nocapture
```
