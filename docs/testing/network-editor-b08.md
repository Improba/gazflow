# Network editor recipe B08

The Studies page provides the **Edit** tab to modify a selected network draft. Creation, connection, separation, and cancellation commands apply to this draft. An open revision becomes a draft. The current network changes upon saving, with the starting version fingerprint `base_sha256`.

In the editor, **Schema** arranges nodes according to their topology and **Coordinates** places specified nodes on a longitude/latitude grid. The Cesium background is available in the **Map** tab. Nodes without coordinates remain accessible in the schema and inspector. Splitting a pipe preserves the upstream identifier, distributes the length across segments, and retains calculation data on both sides. The new node's coordinates are interpolated when both ends have coordinates.

The diagnosis identifies components, missing endpoints, and the absence of a selected node as pressure reference. The graphical reference choice serves for topological validation of the draft. Boundary conditions are entered in their respective forms. For network pressures, the conversion between bar absolute and Pa absolutes preserves SI values during saving.

## Revisions and restart

SQLite stores complete documents and their import metadata for each created revision. Installed and replayed networks preserve their initial state in the history from their first save. The API exposes the history in pages of 100, providing the associated document for each revision identifier. Two imports with the same topology and different metadata may share the same network fingerprint and have distinct revision identifiers. An import of the initial topology of an edited network receives a new network identifier and preserves the edited network.

The editor starts with the current revision and allows comparing the draft against a server revision. Import metadata remains accessible on the original revision. Reopening loads the topology and attributes of that revision. Nominations are accessible by the identifier with which they were imported. The browser also retains up to eight observed copies, sharing a character budget of one million characters.

## Execution

Launch a front-end and an API v2 acceptance test with a disposable SQLite database, then use the command below.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b08-browser.cjs
```

The script imports a two-node network, adds a third node, and connects a pipe and a station. It performs a diagnostic check before connection, two boundary rejections, converts from absolute bar to Pa absolute, handles a null separation, records coordinates and attributes, then compares and reopens the import revision. It then deletes local copies and repeats the comparison and reopening from SQLite. It checks the fingerprint of the current network after both reopenings.

With `GAZFLOW_R01=1`, this same workflow begins in **Import a Network → CSV Tables**. Two distinct imports signal a minimum boundary without unit and a maximum boundary in barg. After correcting headers, the browser imports the synthetic benchmark and proceeds to **Map and Revisions**. The added pipe is then modified with a back-and-forth between absolute bar and Pascal units. The acceptance test reopens both original and modified revisions, exports SI tables, and reimports their content via the same form to verify objects and attributes. In protected mode, provide an Edition identity for the acceptance test in `GAZFLOW_D06_EDITOR_TOKEN`. The GasLib-39 benchmark for the six minima remains distinct.

The Rust server tests additionally cover migration of a database with study archives, rollback of an import whose naming fails, pagination, conflicts between two SQLite instances, reopening after repository restart, and preservation of a network after its first save.
