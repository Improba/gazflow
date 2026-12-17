"""Injecter la panne dans le seul processus de test, après écriture réelle du curseur D07."""

import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "d07"))
import connecteurs

write = connecteurs.write_new


def interrupt_after_checkpoint(path, data):
    write(path, data)
    if path.name == "transport-checkpoint.json":
        os._exit(71)


if __name__ == "__main__":
    connecteurs.write_new = interrupt_after_checkpoint
    sys.exit(connecteurs.main())
