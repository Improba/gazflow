# Science — GazFlow

Physical model, known limits, and validation thresholds. Product UI and the GasLib-11 jour / pointe demo: [root README](../../README.md). NoVa product path: [limitations.md §2.2](limitations.md).

| Document | Contents |
| --- | --- |
| [Thermique stationnaire v2](model/05-thermal.md) | Profils de conduite, enthalpie aux nœuds, détente, compression et bilan d’énergie |
| [equations.md](equations.md) | Isothermal P², fixed-Reynolds friction, EOS (Papay, PR-78 blend, GERG), equipment, parabolic transient model |
| [limitations.md](limitations.md) | Model, numerical, GasLib transport, **NoVa UI / API** (§2.2) |
| [validation.md](validation.md) | Analytical tests, protocol T1–T16, H₂ blend, GasLib-582 / IPOPT notes |
| [Calibration du noyau v2](model/09-calibration.md) | Mesures horodatées, sensibilités, identifiabilité et intervalles |
| [audit-2026-12.md](audit-2026-12.md) | Findings on the 0.2.0 engine and their status |

For the NaTran briefing (4 September 2026): start with **limitations.md** §2.2 for product behaviour; **equations.md** if the question is the model. Do not cite the GasLib-11 &lt; 5 % pressure test in a client session (see [gaslib-11-quarantine.md](../testing/gaslib-11-quarantine.md)).
