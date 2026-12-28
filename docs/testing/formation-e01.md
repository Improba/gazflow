# E01 · Training on isolated scenario

Exercise R16 uses the `exit01` output from the public GasLib-11 network. The instructor conducts the scenario and the trainee monitors pressure, acknowledges a visible alert, and can set the simulated withdrawal limit. Pressure follows a prescribed synthetic time series. The GasLib fingerprint identifies the reference topology of the exercise.

## Conduct the session with two users on one workstation

Use Python 3 and the Rust bridge of [rejeu D01](replay-d01.md), already compiled, with the local GasLib file. The command starts the console and the archive reader, without a server or network access. Provide a new archive path.

```bash
e01_archive=$(mktemp -d)/seance.json
python3 -B scripts/formation-e01/formation.py guider \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_archive"
```

1. Select **Instructor (I01)** or **Trainee (S01)**. The workstation displays the role that acts, the virtual time, the received pressure, the alert, the acknowledgment, and the simulated limit.
2. The instructor advances the clock by impulses in seconds, with a point or comma and up to three decimal places. One impulse second represents 2.5 virtual seconds. It can pause and resume. During pause, impulses freeze the clock and the trainee's decisions are rejected.
3. To pass the workstation, select **0**, then choose the role of the person taking control. The trainee can acknowledge the visible alert and enter a simulated withdrawal limit in whole kg/s. The menu allows the trainee to select their response.
4. At the end of the window, the instructor closes the active session. The debriefing displays the actual decisions taken and their points, the total and the number of accepted and rejected actions. The archive is then written. **q** exits the session without writing an archive.

A input that does not match the menu or the required type is re-prompted. An action included in the scenario but rejected by it is logged with its reason. Ending input before closure exits with an error and no archive is saved. The interface displays the known measurement at the current instant and retains the future chronology and the outside schedule off-screen. Identities are declared for the exercise, and the handover between participants is based on the two present individuals.

The archive preserves the scenario, identities, virtual dates, rejections, and states. It also contains the complete chronology and the criteria enabling independent replay. The instructor keeps separate archives and correction examples during the session.

## Replay and verify the archive

```bash
python3 -B scripts/formation-e01/formation.py rejouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_archive"
```

Replay reconstructs the entire session and requires byte-for-byte equality. The `jouer --actions` mode remains available to provide JSON commands line by line in an automated recipe. The `guider` and `jouer` modes use the same session engine, the same rational clock, and the same archive v1.

To read the journal after the session, append `--lisible` to the `rejouer` command. After verification, the console displays the UTC start time, each action in order, and its resulting state. Acquittal, simulated limit, pressure, rejections, and points are visible on the terminal. The command without options returns the JSON debriefing for automated recipes.

## Recipe R16 for the instructor

In a backend container with no network, no published port, and with the GasLib repository and corpus mounted read-only, build the [replay D07](connecteurs-d07.md) from `/app/back`. Use a Cargo target and an injectable temporary directory, within the shared CPU budget of the host.

```bash
cargo build --offline --locked --jobs 2 -p gazflow-study --example replay_d07
export E01_REPLAY_BINARY="${CARGO_TARGET_DIR:-/app/back/target}/debug/examples/replay_d07"
export E01_GASLIB_NETWORK=/app/back/dat/GasLib-11.net
cd /app
python3 -B -m unittest discover -s scripts/formation-e01 -v
```

Integrated tests compare the guided path against the reference file, replay archives, and reject any modified score. They verify dates, pauses, rejections, and available measurements. Without recipe variables, unit tests cover the console and engine using dummy D01.

<details> <summary>Reproducible control sequence and expected result</summary>

The reference case attempts an early acceptance, checks the pause and restart, then accepts at 40 s, sets the limit to 50 s, and closes at 90 s. The expected score is 2 out of 2. The file `scripts/formation-e01/attendus.json` fixes the reference states.

```bash
e01_dir=$(mktemp -d)
printf '%s\n' \
  1 1 12 0 2 1 \
  0 1 1 2 2 1 12 3 1 2 \
  0 2 1 0 1 1 4 \
  0 2 2 18 0 1 1 4 1 12 4 |
python3 -B scripts/formation-e01/formation.py guider \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_dir/guide.json"
python3 -B scripts/formation-e01/formation.py jouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --actions scripts/formation-e01/actions-reference.jsonl --archive "$e01_dir/temoin.json"
cmp "$e01_dir/guide.json" "$e01_dir/temoin.json"
python3 -B scripts/formation-e01/formation.py rejouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_dir/guide.json" --lisible
```

</details>

The withdrawal limit evolves within the pedagogical state. The session evaluates this simulated scenario and its replay. The assessment of an operational competence and the control of installations remain out of scope.

The pause preserves the current session state. After closing the program, the replay starts from the initial state with the actions of the closed archive. It requires the local bridge and the topology file whose fingerprint is declared. The verification establishes content reproducibility and roles remain declarative on the shared workstation.
