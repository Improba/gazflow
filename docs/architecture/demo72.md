# GasLib-11 demo catalogue

The [gaslib11/v1 profile](../../back/crates/gazflow-server/demos/gaslib11/v1/profile.json)
and its two SCNs belong to the server. They are shared by HTTP and the offline
CLI. The study library accepts explicit resolver defaults and has no built-in
network names. Historical validation inputs keep their original paths.
Regression tests compare the SCN bytes and the service settings with those inputs.

## Selection

1. Only a local catalogue document with the expected network identifier and
   typed network SHA-256 qualifies. A persisted head, import or archived
   network does not qualify, even if its content is identical.
2. Stored nominations take priority and never inherit demo settings. The
   bundled day and peak SCNs come next on an eligible network. The installed
   SCN is read once per resolution. Its original bytes must match the pinned
   digest to qualify for the same defaults. Other valid installed files stay
   available as ordinary nominations.
3. The [v2 catalogue](api-v2.md) advertises the version, network fingerprint,
   eligible IDs and initial pressure reference in the optional `demo_profile`
   field. The UI also checks the loaded revision and local nomination entries.
   The server repeats its own checks at calculation time. The existing
   `nomination_sha256` still covers parsed nomination data and densities.
4. The default initial reference is 6 MPa absolute at `entry01`. It does
   not prescribe a fixed operating pressure. An explicit node and pressure
   replace it together. A nonempty station map replaces both initial station
   commands as a unit. The response retains the existing provenance fields
   and the controls for replay.

Inline SCNs and explicit boundaries require a pressure reference. A changed
installed SCN may still have the same parsed fingerprint after a whitespace
edit. Its demo settings are then unavailable until the original file is restored.
See the [day and peak walkthrough](../quickstart.md#4-validate-a-nomination).
