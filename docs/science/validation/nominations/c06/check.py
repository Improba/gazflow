"""Vérifie les résultats R09 avec HiGHS et sans solveur mixte."""

import json
from math import isclose
from pathlib import Path
import sys


def main():
    if not __debug__:
        raise RuntimeError("Réactiver les assertions Python pour vérifier la recette")
    mixed, unavailable, disabled = (json.loads(Path(path).read_bytes()) for path in sys.argv[1:])
    expected = {
        "nominal": (2, ["economique"], 12, "verified_witness"),
        "indisponibilite": (1, ["secours"], 15, "verified_witness"),
        "contre-exemple": (2, ["economique", "secours"], None, "model_exhausted"),
        "aucune-machine": (0, [], None, "model_exhausted"),
        "repli-apres-rejet": (2, ["economique", "secours"], 15, "verified_witness"),
    }
    assert set(mixed["cases"]) == set(expected)
    for key, (examined, choices, cost, status) in expected.items():
        result = mixed["cases"][key]
        ref = result["exhaustive"]
        assert ref["examined"] == examined and not ref["remaining"]
        assert result["mixed"]["status"] == status
        proposals = result["mixed"]["proposals"]
        assert [p["candidate"]["choices"]["machine"] for p in proposals] == choices
        assert all(p["candidate"]["case_sha256"] == mixed["fixture_sha256"] for p in proposals)
        best = result["best_verified"]
        if cost is None:
            assert best is None
        else:
            replay = best["replay"]
            assert replay["cost"] == cost and replay["outlet_injection_kg_s"] == -40.0
            assert isclose(replay["outlet_pressure_pa_abs"], 4076138.065, abs_tol=0.01)
            assert proposals[-1]["replay"] == replay
        for other, state in ((unavailable, "unavailable"), (disabled, "disabled")):
            assert other["fixture_sha256"] == mixed["fixture_sha256"]
            assert other["cases"][key]["exhaustive"] == ref
            assert other["cases"][key]["best_verified"] == best
            assert other["cases"][key]["mixed"] == {"status": state, "proposals": []}
    for scenario, count in (("contre-exemple", 2), ("repli-apres-rejet", 1)):
        for trial in mixed["cases"][scenario]["exhaustive"]["trials"][:count]:
            replay = trial["replay"]
            assert replay["verdict"] == "rejected_point"
            assert any(m["object"] == "c" and m["quantity"] == "nominated_pressure" and m["margin_si"] < 0
                       for m in replay["violations"])
    print("C06 : cinq scénarios vérifiés et références identiques avec/sans étage mixte.")


if __name__ == "__main__":
    main()
