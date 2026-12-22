"""Dériver les quatre séries de baisse visibles dans l'interface, essai N₂ 11."""
import json
from pathlib import Path
import sys
from hashlib import sha256
from comparer import HERE, MEASURES


def fixture():
    source = (HERE / "mesures.json").read_bytes()
    if sha256(source).hexdigest() != MEASURES:
        raise ValueError("Relevés modifiés")
    data = json.loads(source)
    model = json.loads((HERE.parent / "paroi/resultats.json").read_bytes())
    if model["observations_sha256"] != MEASURES:
        raise ValueError("Le banc de paroi utilise des mesures différentes")
    taps = []
    for name in ("PT201", "PT212", "PT215", "PT216"):
        channel = data["channels"][name]
        taps.append(dict(name=name, position_m=round(61.654 + channel["distance_m"], 3),
                         drops_bar=channel["drops_bar"]["0"],
                         steel_drops_bar=model["steel_drops_bar"][name]))
    return dict(doi=data["doi"], attribution=data["metadata"]["source_citation"],
                license="CC BY 4.0", transformation="Essai 11, baisses locales médianes à ±100 µs",
                steel_reference="Euler HEOS, 2048 cellules, frottement et 32 couches d’acier, précalcul hors moteur",
                first_index=70, taps=taps)


if __name__ == "__main__":
    result = json.dumps(fixture(), indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    if len(sys.argv) > 1:
        if result != Path(sys.argv[1]).read_text(encoding="utf-8"):
            raise ValueError("Mesures de l’interface divergentes")
    else:
        sys.stdout.write(result)
