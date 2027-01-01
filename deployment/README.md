# Deploying GazFlow

| Need | Directory | Delivery |
|---|---|---|
| An engineer's workstation without Docker or a separate server | [desktop](desktop/) | Windows installer, `.deb` package or AppImage |
| A shared server | [web](web/) | One Docker image serving the engine and UI |
| Development | [docker-compose.yml](../docker-compose.yml) at the repository root | Hot reload, see [getting started](../docs/quickstart.md) |

All three use the same engine with IPOPT and the same UI.

## Thread count

GazFlow reserves **at most four computation threads per engine**. The web
server, command line and desktop application take half the visible logical
processors, rounded down, with a minimum of one. A positive manual limit
can lower this ceiling. It cannot raise it.

| Visible processors | Automatic limit | Requested limit of 32 | Requested limit of 2 |
|---:|---:|---:|---:|
| 1 to 3 | 1 | 1 | 1 |
| 4 or 5 | 2 | 2 | 2 |
| 6 or 7 | 3 | 3 | 2 |
| 8 or more, including 22 and 32 | 4 | 4 | 2 |

- **Desktop**. Select “Puissance de calcul” (computing power) in Réglages
  (Settings). Applying a change restarts the engine. Older settings above
  the ceiling are capped automatically when the application opens.
- **Web**. Set `GAZFLOW_MAX_THREADS=2` in `.env` to request at most two
  workers, then run `docker compose up -d`. An empty value selects the
  automatic limit. An invalid value suspends calculations and logs the reason.
- **Command line**. Use `GAZFLOW_MAX_THREADS=1 gazflow-back run study.json`
  for a single computation worker.

On Linux, visible capacity accounts for affinity and visible cgroup quotas.
Concurrent studies share the worker budget. OpenMP, OpenBLAS and MKL each
use one thread. The engine can also have waiting threads for network I/O.
Local limits apply per process. For several backend commands on the same
host or for fractional CPU time on a single processor, use the
[quota launcher](../docs/testing/cpu-budget.md).

Builds run separately. Local web and desktop builds default to one Cargo job.
Set `CARGO_BUILD_JOBS` for a preallocated build budget. The Windows IPOPT
Docker build also defaults to one job and accepts `--build-arg BUILD_JOBS=2`
when two CPUs have been reserved. Keep these overrides within the host budget.

A higher maximum offers little speedup for an individual study. The engine
runs IPOPT calls sequentially and distributes only some tasks, such as N-1
outages. The following measurements were taken on 23 December 2026 on a
synthetic 144-node meshed network, using a 22-thread machine shared with
other calculations. The 20-thread measurement predates the current ceiling.

| N-1 study | 1 thread | 4 threads | 20 threads |
|---|---|---|---|
| 200 cases, fixed controls | 7.5 s | 5.6 s | 5.0 s |
| 24 cases, controls readjusted by IPOPT | 20.8 s | 20.9 s | 16.0 s |

## Web server

```bash
cd deployment/web
cp .env.example .env
docker compose up -d --build
```

The UI is available at <http://127.0.0.1:3001>. Networks and studies reside
in the `data` volume mounted at `/data`. To provide access from other
workstations, place the service behind an HTTPS proxy and enable
[access control](../docs/testing/access-and-restore-d06.md). Without it, anyone who reaches the port can read and
modify studies.

### Origins and hostnames

The UI calls the API from its own origin. By default, the server grants
no CORS permissions. Without access control, it also returns 403 in the
following cases.

- The `Host` header specifies a name other than `localhost`, `127.0.0.1`,
  `[::1]` or a name listed in `GAZFLOW_ALLOWED_HOSTS`. This prevents a hostile
  page from targeting the local port under its own domain name (DNS rebinding).
- The request's `Origin` header identifies another site, including for an
  import form or WebSocket. This prevents another open page from using
  the engineer's browser as a relay.

Scripts and `curl` omit `Origin` and remain allowed. In protected mode, the
token suffices and neither check applies.

| Variable | Default | Purpose |
|---|---|---|
| `GAZFLOW_ALLOWED_HOSTS` | empty | Additional hostnames allowed beyond loopback, comma-separated without scheme or port. Required when an instance without access control is reached under another name, for example via a proxy that preserves `Host` |
| `GAZFLOW_CORS_ORIGINS` | empty | Exact origins (`https://outil.exemple.fr`) allowed to call the API from another page. `*` is rejected |

The [development Compose file](../docker-compose.yml) publishes ports 3001 and 9000 on
`127.0.0.1` and sets `GAZFLOW_ALLOWED_HOSTS=back` because the frontend proxy
rewrites `Host` to `back:3001`. Set `GAZFLOW_BACK_LISTEN` and
`GAZFLOW_FRONT_LISTEN` in a root-level `.env` file to expose these ports to
the network, for example `0.0.0.0:9000`. Opening the UI using the workstation
address then also requires `GAZFLOW_ALLOWED_HOSTS=back,192.168.1.10`
(adjust the address).

### Calculation size

The server rejects a study with 400 before allocating resources if it exceeds
2,000,000 cells (`GAZFLOW_MAX_CELLS`), 31 simulated days
(`GAZFLOW_MAX_DURATION_S`, in seconds) or an admission count of 2,000,000 steps
(`GAZFLOW_MAX_STEPS`). By default this count is the duration divided by
`step_control.max_seconds`, rounded up. [Local step ceilings](../docs/architecture/refinement71.md)
count windows and gaps separately and apply the post-jump cap to the entire
horizon for admission. The largest case in the
repository, GasLib-4197, stays below 400,000 cells. These limits protect
server memory and computation slots. An empty value retains the default.
An invalid value prevents startup. Request bodies are limited to 32 MiB for
calculations or network revisions and 64 MiB for imports or study packages.
See [API v2](../docs/architecture/api-v2.md#origins-limits-and-errors).

### SQLite database

Migration 6 adds the status, model version and network fingerprint of each
calculation to `v2_runs`, populated when saving. Listing runs no longer reads
full results for new calculations. Earlier calculations remain unchanged
and their list entries are still read from the results. Migration is immediate
regardless of database size. Older binaries reject a migrated database.
Keep a [backup](../docs/testing/access-and-restore-d06.md) before upgrading to allow rollback. The server remains
usable if a request fails abruptly during database access. It rolls back
the interrupted transaction and recovers the lock.

## Desktop application

A [Tauri](../desktop/) window starts the server engine on the local interface and
displays the web UI. Desktop-specific code is confined to
[desktop](../desktop/), [desktop.ts](../front/src/services/desktop.ts) and the [Settings page](../front/src/pages/DesktopSettingsPage.vue).

- The engine listens only on `127.0.0.1` and rejects requests without the
  random secret generated at each launch. Other accounts on the workstation
  and browser pages cannot access studies. The web server's `Host` and
  `Origin` checks also apply. The window uses `127.0.0.1` and its own origin.
- The engine stops when the window closes. A queued calculation resumes
  when the application reopens.
- The OpenStreetMap basemap comes from the internet, sending the coordinates
  of the displayed area to that service. Everything else works offline.

| | Linux | Windows |
|---|---|---|
| Studies and networks | `~/.local/share/fr.improba.gazflow/donnees` | `%LOCALAPPDATA%\fr.improba.gazflow\donnees` |
| Engine log | `~/.local/share/fr.improba.gazflow/logs` | `%LOCALAPPDATA%\fr.improba.gazflow\logs` |

Uninstalling preserves these directories.

### Building

Linux requires only Docker.

```bash
./deployment/desktop/build-linux.sh
./deployment/desktop/test-linux.sh
```

The output is in `desktop/dist/`. It requires Ubuntu 22.04, Debian 12 or
later. The second script installs the `.deb` on three clean systems and
drives the application.

Windows requires two steps. First, build IPOPT on Linux with Docker using
the same sources as the web version.

```bash
docker build -f deployment/desktop/ipopt-windows.Dockerfile -o desktop/work/ipopt deployment/desktop
```

Then build the installer on Windows with Python, Node 20, rustup and the
MSVC tools by running `python deployment/desktop/build.py`. The [archived build procedure](../docs/testing/workflow-history/desktop.yml)
records installation and smoke tests. Packaging is now local and explicit.

### IPOPT and licensing

| | IPOPT | Linear solver | Linear algebra |
|---|---|---|---|
| Web | 3.11.9 | MUMPS 5.5.1, Scotch | Reference BLAS and LAPACK |
| Linux | 3.11.9 | MUMPS 5.4.1, Scotch | Reference BLAS and LAPACK |
| Windows | 3.11.9, [built for Windows](desktop/ipopt-windows.Dockerfile) | MUMPS 5.4.1, PORD | Reference BLAS and LAPACK |

All platforms use the same IPOPT version. With 3.14.20 the search misses
a point found with 3.11.9
(`passing_check_valve_has_a_relaxed_nlp_path_and_an_exact_replay`).
The Windows library also uses `exp`, `log` and `pow` functions equivalent to
those on Linux. The compiler's versions differed in the last digit and
shifted a zero-flow point. Rerun `nova_nlp`, `nova_search` and `nova_verify`
before any version change. The last decimal places may vary across systems.
The hydraulic engine replays every point found by IPOPT before declaring
it verified.

Shapefile, GeoJSON and CSV imports use Python and pyproj. The `.deb` requires
system packages for both. The Windows installer includes [pinned versions](desktop/python-windows.json).
The AppImage uses system Python and requires `python3-pyproj` only for this import.

IPOPT (EPL) and MUMPS (CeCILL-C) permit redistribution in a commercial
product provided that their licenses are included and the source code
location is specified. HSL solvers and Intel MKL are subject to other terms
and are absent. The installer places all license texts in `licences/`,
accessible from Settings. This technical summary does not replace a legal
review before a sale.

### Windows signing

The installer is unsigned. Windows therefore displays “Unknown publisher”
and corporate IT may block it. A code-signing certificate issued to Improba
is required and must then be configured in the `bundle.windows` section of
[tauri.conf.json](../desktop/tauri.conf.json).
