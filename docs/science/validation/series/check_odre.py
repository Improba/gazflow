"""Reconcile A02's four equilibria with the frozen independent pressure and inlet flow."""
import argparse
import json
from pathlib import Path

from compare_series import compare, file_hash, require


CORPUS = Path(__file__).resolve().parents[3] / "testing/corpus/synthetic/odre"


def check_campaign(report):
    manifest = CORPUS / "manifest.json"
    expected_file = CORPUS / "attendus.json"
    fingerprint = file_hash(manifest)
    expected_hash = json.loads(manifest.read_bytes())["fichiers_sha256"]["attendus.json"]
    require(report["corpus_sha256"] == fingerprint, "Campagne et manifeste incompatibles")
    require(file_hash(expected_file) == expected_hash, "Référence A02 modifiée")
    expected = json.loads(expected_file.read_bytes())["conduites"]
    require([row["debit_kg_s"] for row in expected] == [0, 6, 12, 18], "Quatre débits requis")
    checks = []
    for case, run in zip(expected, report["regimes"], strict=True):
        flow = case["debit_kg_s"]
        require(run["debit_kg_s"] == flow and run["status"] == "converged", "Régime absent ou incompatible")
        times = list(range(60, case["duree_s"] + 1, 60))
        require(run["accepted_step_count"] == len(times) and run["last_accepted_time_s"] == times[-1],
                "Couverture incomplète du maintien")
        # Only the downstream pressure and upstream flow are predictions.
        for quantity, obj, unit, field, target, tolerance, threshold in [
            ("pressure_pa_abs", "aval", "Pa_abs", "pressure_pa_abs", case["pression_aval_pa"],
             case["erreur_p_max_pa"], case["pression_amont_pa"]),
            ("mass_flow_kg_s", "tube.inlet", "kg/s", "inlet_mass_flow_kg_s", flow,
             case["erreur_debit_max_kg_s"], 0),
        ]:
            common = dict(case_id=f"A02-{flow:g}", input_sha256=fingerprint, object_id=obj,
                          quantity=quantity, unit=unit, role="predicted")
            ref = dict(
                common, kind="constructed", times_s=times, values=[target] * len(times),
                source=dict(name="Conduite fictive A02", version="1", license="Voir LICENSE du dépôt",
                            url=None, sha256=expected_hash,
                            method="Équilibre isotherme de Nikuradse et conservation de la masse."),
                criteria=dict(absolute=tolerance, relative=0, limit=threshold,
                              justification="Seuils numériques A02. Décision de test sur pression amont ou sens du débit."),
            )
            obs = dict(common, engine_revision=report["revision_gazflow_declaree"],
                       times_s=run["times_s"], values=run[field])
            checks.append(compare(ref, obs))
    return checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    path = parser.parse_args().report
    try:
        results = check_campaign(json.loads(path.read_bytes()))
        print(json.dumps({"report_sha256": file_hash(path), "checks": results},
                         indent=2, allow_nan=False, ensure_ascii=False))
    except (OSError, KeyError, TypeError, ValueError, OverflowError) as error:
        parser.exit(2, f"{error}\n")
    raise SystemExit(0 if all(row["passed"] for row in results) else 1)
