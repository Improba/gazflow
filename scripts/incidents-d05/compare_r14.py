"""Recouper séparément le témoin courant, D05 réservé et le contexte public D10."""
import argparse
import json
from pathlib import Path
import sys
from clock_r14 import HERE, LOSS, digest, freeze, load, require


def review(repo, archives, d10):
    import audit_losses
    import recette
    import score
    spec = load(repo / "scripts/d10/protocole.json")
    catalog = recette.Catalog(spec["evidence"], repo, archives)
    reserved = recette.historical(catalog, ["d05_score","d05_protocol","d05_public"], recette.d05)
    public = recette.historical(catalog, ["d01_public"], recette.d01_public)
    require(reserved["status"] == public["status"] == "preuve_historique"
            and reserved == d10["simulations"]["D05"] and public == d10["simulations"]["D01_H2_SimNet"],
            "les pièces D10 ne reproduisent pas les résultats historiques D05 ou D01")
    spec = catalog.load("d05_protocol")
    history = catalog.path("d05_score").parent
    controls = audit_losses.inspect(history, history/"entrees")
    require(not controls["désaccords_règle_archive"], "pertes historiques non reproduites")
    results = score.campaign(spec, load(history/"entrees/holdout-truth.json"), load(history/"holdout-diagnoses.json"))
    development, test = (spec["scenarios"][k] for k in ("development", "holdout"))
    for name in ("id", "seed"):
        require(len({case[name] for case in development + test}) == len(development)+len(test),
                "trajectoires de développement et d’évaluation confondues")
    require(results["total"] == reserved["total"] and results["by_regime"] == reserved["par_regime"]
            and {run["id"]:run["unobservable"] for run in results["runs"]} == reserved["periodes_non_observables"]
            and score.gates(results, spec["scoring"]["gates"]) == reserved["criteres"]
            and results["total"][LOSS]["frames"] == 627, "campagne ou périodes D05 modifiées")
    sim = repo / "docs/science/validation/series/h2-simnet/protocol.json"
    evidence = catalog.load("d01_public")
    data = load(sim)
    require(digest(sim) == evidence["protocol_sha256"] and data["sha256"] == evidence["archive_sha256"]
            and data["scenario"] == "down" and data["evaluation_seconds_half_open"] == [5000,20000]
            and public["values"] == 15000*len(public["channels"]) and public["physical_validation"] == "not_assessed",
            "couverture ou provenance H₂-SimNet différente")
    return {"D05": {"score_sha256":digest(catalog.path("d05_score")), "loss":results["total"][LOSS],
                    "by_regime":{name:row[LOSS] for name,row in results["by_regime"].items()}},
            "H2-SimNet":{"scenario":data["scenario"],"values":public["values"],
                         "use":"nominal_context_only","physical_validation":public["physical_validation"]}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=HERE)
    parser.add_argument("archives",type=Path)
    parser.add_argument("d10",type=Path)
    parser.add_argument("folder",type=Path)
    args = parser.parse_args()
    frozen, protocol = freeze(args.repo)
    sys.path[:0] = [str(args.repo.resolve()/"scripts"/p) for p in ("incidents-d05","d10")]
    from check_clock_r14 import verify
    result = {"d10_sha256":digest(args.d10),
              "historical":review(args.repo,args.archives,load(args.d10)),
              "clock":verify(args.folder, frozen, protocol)}
    print(json.dumps(result,ensure_ascii=False,indent=2,allow_nan=False))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, IndexError, OSError) as exc:
        sys.exit(f"Contrôle croisé R14 impossible, {exc}")
