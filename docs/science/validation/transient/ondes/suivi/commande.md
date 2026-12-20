# Examiner une fermeture sur une conduite isolée

La commande expérimentale `gazflow-pipe` permet de répondre à deux questions.
À quel pas la pression aval passe-t-elle sous le seuil de fermeture et quelle
masse reste-t-il dans la conduite après l’action ? Elle utilise le
[transport caractéristique](../../../../model/02-pipe.md#volumes-finis-caractéristiques-sur-une-conduite-isolée).
Le calcul de réseau par TR-BDF2 et ses archives conservent leur propre méthode.

## Exécuter un cas

Depuis la racine du dépôt, sur un poste configuré pour le projet, lancer

```sh
d=docs/science/validation/transient/ondes/suivi
docker compose run --rm --no-deps -T back cargo run --quiet --locked --release \
  -p gazflow-study --bin gazflow-pipe < "$d/etude.json" > resultat.json
```

[Le cas fourni](etude.json) décrit une conduite horizontale de 1 600 m en
équilibre initial. L’aval est fermé. La pression amont imposée suit une
rampe affine par morceaux, en secondes et Pa absolus. La fermeture amont
intervient au premier échantillon de pression aval strictement inférieur
au seuil. Le calcul à 64 mailles donne `action_s = 6.75`. Ce déclenchement
ne supprime pas l’infraction à la limite aval indépendante de 2 999 800 Pa.

Les modes de fermeture sont exclusifs. Choisir `{"kind":"never"}` pour
conserver la pression amont imposée ou `{"kind":"at","time_s":6.75}` pour
une fermeture programmée. Une mesure à la date d’action décrit l’état
avant fermeture. Le pas suivant tient compte de la paroi. Pour la détection
sur seuil, on reprend à un demi-pas, puis on raccorde les instants de sortie
comme sur le calendrier R03. Le dispositif ne recherche aucun franchissement
entre deux échantillons. Le temps `action_s` vaut `null` en l’absence de fermeture.

Les dates `profile_times_s` imposent des fins de pas supplémentaires et
peuvent donc modifier l’échantillonnage du seuil. Elles sont strictement
croissantes. La rampe couvre toute la durée, ou au minimum la date d’une
fermeture programmée. La durée d’un pas doit rester strictement inférieure
au temps de traversée. Une entrée ou une étape invalide interrompt la
commande avec un code non nul. Limites du programme en ligne de commande,
4 Mio de JSON en entrée, 100 000 pas, 50 millions de mailles cumulées sur
les pas et un million de valeurs de profil par grandeur.

## Lire les résultats

* `initial_mass_kg` donne le stock initial. Dans `samples`, chaque pas donne
  le temps de fin `t`, les pressions absolues `inlet_pa` et `outlet_pa`,
  le débit instantané amont `flow` en kg/s et le stock `mass` en kg.
* `inlet_kg` et `outlet_kg` sont les transferts intégrés pendant le pas.
  Le défaut signé `defect_kg` et le maximum absolu par maille
  `local_defect_kg` servent au contrôle de conservation.
* Dans `profiles`, chaque paire donne la pression **relative à p₀** en Pa
  et le débit massique en kg/s, moyennés sur une maille. L’ordre va de
  l’amont à l’aval. `invariant_range_pa` couvre les deux invariants relatifs
  aux fins de pas, état initial inclus.

## Vérification indépendante

Le [lecteur](verifier_rust.py) envoie au binaire uniquement la géométrie,
les commandes et le calendrier. Il évalue les sorties avec le
[contrat R03](../../r03-web/README.md) et les [profils décalés](../protocole.md).
Dans le conteneur de développement, construire le binaire puis utiliser le
lecteur Python avec le chemin du binaire depuis le même environnement.

```sh
cargo build --locked --release -p gazflow-study --bin gazflow-pipe
cargo test --locked -p gazflow-core --lib characteristic_pipe
cargo test --locked -p gazflow-study --lib characteristic_pipe
python3 -B ../docs/science/validation/transient/ondes/suivi/verifier_rust.py target/release/gazflow-pipe
```

| Mailles | Fermeture sur seuil | Erreur maximale de pression aval avec fermeture | Erreur maximale sans fermeture |
|---:|---:|---:|---:|
| 64 | 6,75 s | 5,85742 Pa | 0,000061 Pa |
| 128 | 6,6875 s | 2,92877 Pa | 0,000019 Pa |
| 256 | 6,65625 s | 1,46440 Pa | 0,000005 Pa |

Par rapport à la référence dissipative, les six trajectoires respectent
les seuils de pression, débit et masse. Le plus grand rapport de raffinement
sur les critères R03 vaut 0,507 pour une limite de 0,6. Sur les seize essais
à fronts décalés, le plus grand rapport en norme L¹ vaut 0,420 pour une
limite de 1/√2. Ces observations portent sur une seule conduite initialement
au repos avec un seul front de fermeture suivi. Les [résultats de la simulation de réseau TR-BDF2](../../r03-web/reproduction.md) et les [limites du suivi](README.md)
restent applicables.

## Vérifier l’interface et les six exports

Dans la page des transitoires, ouvrir **Fermeture sur une conduite isolée**
puis **Charger l’exemple de fermeture**. Choisir le maillage, la durée
maximale d’un pas et le seuil de fermeture. Après calcul, **Exporter le
dossier conduite** conserve la requête, le résultat et la limite aval.
Le service accepte 4 096 mailles, 10 000 pas et deux millions de mailles
cumulées au plus. Les limites s’appliquent simultanément.

Pour automatiser le contrôle, utiliser un service de test isolé sans
authentification avec une interface de la même révision. Le serveur
d’interface doit transmettre les requêtes `/api/v2` au service. Depuis la
racine, avec Chromium et Playwright installés, adapter l’origine de test
et, si nécessaire, définir `PLAYWRIGHT_MODULE` avec le chemin du module.

```sh
d=docs/science/validation/transient/ondes/suivi
out=$(mktemp -d)
export GAZFLOW_FRONT_URL=http://127.0.0.1:9000
export PIPE_STUDY_DIR="$out/essais"
node scripts/test-characteristic-pipe.cjs > "$out/replay.log" &&
python3 -B "$d/verifier_web.py" "$PIPE_STUDY_DIR" "$out/replay.log" > "$out/web.json"
```

Le navigateur contrôle les valeurs affichées et compare chaque export à
la réponse du service. Le lecteur Python vérifie les empreintes des six
dossiers et de la session puis réapplique les critères numériques.
Les deux seuils testés permettent de distinguer une fermeture de l’absence
d’action. Les six décisions de pression aval sont défavorables.

Les six essais de l’interface sur Chromium 141 reproduisent les instants
d’action, les pressions minimales, les stocks et les bilans du programme.
La courbe représente la pression aval moins la limite basse. Les segments
relient les relevés. À 64, 128 et 256 mailles, le premier relevé strictement
sous la limite est à 6,5 s, 6,4375 s et 6,40625 s, respectivement.
La ligne verticale marque l’action. La fermeture amont ne protège pas
la pression aval dans cet exemple. Son onde n’atteint pas l’aval avant 8 s.
