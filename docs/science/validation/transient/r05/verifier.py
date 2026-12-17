"""Contrôle indépendant des 38 pas publiés par l’exemple Rust R05."""

import csv
import json
import sys
from decimal import Decimal as D, getcontext
from pathlib import Path

getcontext().prec = 55
PI = D("3.141592653589793238462643383279502884197169399375105820974944")
AREA = PI / 100
K = AREA * (D(300000) / 192).sqrt() / 1000


def check(ok, where, criterion):
    if not ok:
        raise ValueError(f"{where} · {criterion}")


def reference(t):
    # Solution de m'' = k² (m - 8000), vérifiée sur la branche décroissante.
    check(0 <= K * t < D(2).ln(), t, "horizon après égalisation")
    return 8000 + 2000 * (K * t).exp() + 8000 * (-K * t).exp()


def evaluate(steps, dt, rows):
    fixed = dt == 400
    horizon = 4000 if fixed else 240
    name = "debit" if fixed else "pression"
    check(len(steps) * dt == horizon, dt, "horizon")
    previous = {"inventory_kg": D(18000), "pressure_pa_abs": D(2700000)}
    previous_flow = D("Infinity")
    balances = D(0)
    injected = withdrawn = deficit = D(0)
    first = None
    for i, step in enumerate(steps, start=1):
        t = i * dt
        where = f"{name}, pas {dt} s, temps {t} s"
        check(step["start"] == previous, where, "continuité")
        check(step["end_time_s"] == t and step["duration_s"] == dt, where, "horloge")
        previous = step["end"]
        m, p = previous["inventory_kg"], previous["pressure_pa_abs"]
        check(7200 <= m <= 20000 and abs(p - 150 * m) <= D("1e-3"), where, "état")
        port = step["network"]
        q = port["flow_kg_s"]
        up, down = port["upstream_pa_abs"], port["downstream_pa_abs"]
        loss_error = up - down - 192 * q * q / (2 * (up / 150000) * AREA * AREA)
        check(up >= down > 0 and abs(loss_error) <= D("0.1"), where, "perte de charge")
        in_q, out_q = port["upstream_injection_kg_s"], port["downstream_injection_kg_s"]
        check(0 < q <= 10 and abs(in_q - q) <= D("1e-9")
              and abs(out_q + q) <= D("1e-9"), where, "signes nodaux")
        check(abs(step["withdrawn_kg"] - q * dt) <= D("1e-6"), where, "masse livrée")
        balance = m - step["start"]["inventory_kg"] - step["injected_kg"] - dt * out_q
        balances += balance
        check(max(abs(balance), abs(step["residual_kg"]), abs(balances)) < D("1e-6"),
              where, "bilan local ou cumulé")
        check(step["unaccepted_injection_kg"] == 0, where, "injection non admise")
        if fixed:
            target = max(7200, 18000 - 3 * t)
            if first is None:
                first = step["contact"]
            injected += step["injected_kg"]
            withdrawn += step["withdrawn_kg"]
            deficit += step["unserved_kg"]
            check(abs(q - (5 if t <= 3600 else 2)) <= D("1e-9"), where, "débit livré")
            check(max(abs(injected - 2 * t), abs(withdrawn - (18000 + 2*t - target)),
                      abs(deficit - max(0, 3 * (t - 3600)))) <= D("1e-6"), where, "cumuls")
            check(abs(m - target) <= D("1e-6") and abs(p - 150 * target) <= D("1e-3"),
                  where, "témoin à débit imposé")
        else:
            target = reference(t)
            check(previous_flow > q and down == 2400000, where, "pression aval et décroissance")
            check(step["injected_kg"] == step["unserved_kg"] == 0
                  and step["contact"] is None, where, "transfert libre")
            previous_flow = q
            if dt == 15:
                check(abs(m - target) < 1 and abs(p - 150 * target) < 150, where, "pas fin")
        rows.append((name, dt, t, m, p, q, m - target, p - 150 * target,
                     loss_error, balance, balances))
    if fixed:
        check(first and first["constraints"] == ["minimum_inventory"]
              and first["earliest_s"] <= first["time_s"] == 3600 <= first["latest_s"]
              and first["latest_s"] - first["earliest_s"] <= D("0.1"), name, "contact")
    return abs(rows[-1][6])


def main(path):
    report = json.loads(path.read_text(encoding="utf-8"), parse_float=D)
    rows = []
    previous = None
    for dt in (60, 30, 15):
        error = evaluate(report["pressure_control"][f"{dt}s"], dt, rows)
        if previous is not None:
            check(previous > 3 * error, dt, "raffinement insuffisant")
        previous = error
    evaluate(report["fixed_demand"], 400, rows)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("commande", "pas_s", "temps_s", "stock_kg", "pression_pa_abs", "debit_kg_s",
                     "ecart_stock_kg", "ecart_pression_pa", "ecart_perte_pa", "bilan_kg", "bilan_cumule_kg"))
    for row in rows:
        writer.writerow((*row[:6], *(format(v, ".12g") if v else "0" for v in row[6:])))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
