# CPU quotas of the server and campaigns

## Select an envelope

On Linux with cgroup v2, use the [launcher](../../scripts/cpu/budget.py) from the Docker host. The repository must have its backend image and corpus. The launcher preserves the project's volumes and ports. It exposes ports only upon request. It rejects an absent image. The image build is counted separately in the budget.

```bash
python3 -B scripts/cpu/budget.py --show --scenarios 2 --threads 32
GAZFLOW_MAX_THREADS=1 python3 -B scripts/cpu/budget.py --show --workers 32 --threads 32
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-server --bin gazflow-back --test cpu_budget
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-server --bin gazflow-back --test cpu_budget --features nlp-ipopt
python3 -B scripts/cpu/budget.py --service-ports --scenarios 2 -- cargo run --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
```

The launcher applies the [plan rule](../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization). Capacity C is the minimum of the number of processors accessible by affinity and the visible CPU quotas of the task and its parents. For C ≥ 2, the cumulative ceiling is B = min(4, ⌊C/2⌋). Below two, a worker receives a Docker quota of C/2, rounded down, for a period of 100,000 µs. Quotas below 0.01 CPU are rejected.

The launcher splits B between two commands as soon as B ≥ 2. The first share is ⌈B/2⌉, and the second is ⌊B/2⌋. Each command retains its share throughout its execution, even if it runs alone. Both `--workers` and `GAZFLOW_MAX_THREADS` can reduce this share, including compilation and testing. An oversized request leaves the share unchanged. The launcher allows Linux to select processors among those accessible to the container. It does not assign any specific core.

| Capacity C | Cumulative ceiling | Quota of share 0 | Quota of share 1 |
|---:|---:|---:|---:|
| 1 | 0.5 | 0.5 | unavailable |
| 1.5 | 0.75 | 0.75 | unavailable |
| 2 | 1 | 1 | unavailable |
| 4 | 2 | 1 | 1 |
| 6 | 3 | 2 | 1 |
| 22 | 4 | 2 | 2 |
| 32 | 4 | 2 | 2 |

`--show` previews the Compose override of share 0 without starting Docker. It reads `GAZFLOW_MAX_THREADS` from the shell. A real launch reads the resolved Compose setting, including the project’s `.env`. For a run, the launcher takes the first available share via an abstract Unix socket per share in the Linux network namespace. Docker names `gazflow-backend-cpu-v2-0` and `gazflow-backend-cpu-v2-1` prevent reusing a share whose container survives the launcher. The launcher rejects an unavailable share or a Docker conflict without stopping the other command or replaying the failed one. Service ports and shared work directories remain to be coordinated separately.

This sharing covers launches of this version on the same Docker host with stable host capacity. Before switching versions or changing host quotas, verify that all previous jobs have completed. Direct commands, CI, image builds, and other engines are counted separately. The [functional test C12](../science/validation/planning/c12.md) runs under quota without imposed affinity. The timing measurements of C12 retain its dedicated launcher, a mask identical to the full quota of 1, 2, or 4 CPU cores, and memory bounds. Exclude all other loads during timed measurements.

## Server startup

Without a launcher, the server, offline commands and desktop application use **at most four computation workers**. For the available logical processor count A reported by Rust, the local ceiling is `max(1, min(4, floor(A/2)))`. On Linux, this count accounts for affinity and visible cgroup v1 or v2 quotas. A positive `GAZFLOW_MAX_THREADS` can lower the ceiling. On 32 visible processors, even a request for 32 workers gets four. On a single processor, local mode uses one worker and cannot enforce a fractional CPU time reserve. Use the launcher for such a reserve. See [deployment examples](../../deployment/README.md#thread-count).

`gazflow-back` computes the upper bound before creating Tokio and Rayon workers and preserves the inherited affinity. OpenMP, OpenBLAS, and MKL each receive a limit of one thread. If necessary, the server restarts its own executable with these variables before worker creation.

The launcher passes `GAZFLOW_CPU_HOST_CAPACITY` with C measured on the host, `GAZFLOW_CPU_SHARE` with the partition number, and `GAZFLOW_CPU_QUOTA` with the command quota. Inside the container, it checks the effective quota, accessible processors, and compilation, testing, and simulation limits before transferring control to the command. By default, it requests one simulation slot and four threads, reduced to the quota. On C = 22 with two slots requested per command, each receives two workers and one Rayon thread.

The server verifies that the effective quota remains within B when host capacity is declared. This share already accounts for the host reserve, so the server does not halve it again. The operator of a manual launch is responsible for declaring and sharing capacity among containers. Without declaration, the server applies the above local rule. This mode scales workers but does not guarantee any global CPU time ceiling.

The server requests two simulation slots by default. `GAZFLOW_MAX_CONCURRENT_SIMULATIONS` can change this request. A single semaphore limits HTTP, streaming and the persistent queue to the available workers. One queue task at a time executes per instance. Both local and managed modes limit the **single shared Rayon pool** to the smaller of the positive `RAYON_NUM_THREADS` request and `floor(workers / slots)`. A missing Rayon setting uses the latter. With four workers, one, two or four slots allow at most four, two or one Rayon threads respectively. The product of slots and pool size never exceeds the worker budget. The Docker quota also bounds auxiliary activity over its period. Waiting threads can make the process thread count higher.

The optional [two-block transport sweep](../../back/crates/gazflow-core/src/quality/transport/sweep.rs) requires an explicitly supplied pool of two workers and at least 512 columns. Nested Rayon execution falls back to the serial sweep. The engine does not create an extra transport pool on startup.

At startup the log separates `affinity_count` (the inherited CPU mask size on Linux) from `available` (Rust’s capacity estimate), `workers`, `slots` and `rayon`. In a startup check on 1 January 2027, a Linux container with access to 22 processors and a quota of three CPUs received requests for 32 workers, 32 slots and 32 Rayon threads. The local process reported `1/1/1` for workers, slots and Rayon. With a declared host capacity of 22 and the same three-CPU quota it reported `3/3/1`. Reducing the maximum to one yielded `1/1/1`. In all three processes, OpenMP, OpenBLAS and MKL settings requested at 32 were reset to one. This check covers startup only. The two-client load observations below predate this change.

If the budget cannot be verified, the server retains the consultation routes and suspends computations. This case covers an invalid `GAZFLOW_MAX_THREADS`, an incompatible host declaration, and a host declaration on a system without cgroup v2. New studies and submissions receive HTTP 503 with the field `cpu_budget`. In protected mode, access control and audit logging apply upstream. Without IPOPT, dependent routes retain their response 501. The queue does not request any work before a startup with a valid budget. An existing prefix remains in the database and must be reproduced before new blocks are added. The commands `backup` and `restore` remain available. Controls are performed at startup; restart the service after host quota changes.

## Load-based checks

On the host, execute `python3 -B -m unittest discover -s scripts/cpu -v`. For the [two-client benchmark](../../scripts/cpu/check_clients.py), prepare a backend container with its share's quota, without `cpuset`, with `--network none`, the compiled binary, standard directories under `/app`, the frontend fixtures, and the GasLib-11 files. Declare the measured host capacity as above. Within the container from `/app/back`, run the following command.

```bash
python3 -B /app/scripts/cpu/check_clients.py target/debug/gazflow-back
```

The reference case controls the inherited affinity, the quota mode, and the values of `workers`, `slots`, `rayon`, and `affinity_count` in the server log. It uses a temporary database and a random port. It requests two places and 32 threads, submits a day-long GasLib-11 job to the queue, then runs the same study via HTTP, and compares the results excluding the publication identifier. Overlap observations pertain to ongoing requests. They do not prove simultaneous execution of two solvers. The cumulative CPU time of the process is monitored between the HTTP launch and the end of both responses, with two tolerance clock peaks and a 100 ms period for fractional quotas. This control verifies the ceiling on this reference case. The comparisons between flow distributions, adaptive scheduling, and non-Linux platforms remain to be qualified.

### Quota test on December 17, 2026

On the 22 logical processor node, the 22 remain accessible to the server. The two-CPU quota is verified within the container. An independent computation in progress has access to the other half of the two CPUs. With 32 Rayon threads and two places requested, the server uses two workers, two places, and one Rayon thread. The reference case records 115 overlap samples of requests. The results of 288 steps and 18 blocks match excluding the publication identifier. The server process consumes 6.73 seconds of CPU time in 3.615 seconds elapsed in debug profiling. The test focuses on the ceiling and result fidelity during another simulation. It does not measure a speed gain.

### Historical test with fixed affinity on December 17, 2026

This record pertains to the previous launcher.

On the 22 logical processor node, the request for 32 Rayon threads and two time slots results in a common ceiling of four CPUs, with affinity set on 0, 1, 3, and 6. The reference case records 75 overlap samples of requests. The results of 288 steps and 18 blocks match excluding the publication identifier. The processing consumes 4.73 seconds of CPU time in 2.922 seconds elapsed during debug profiling. This control focuses on compliance with the ceiling and result fidelity.
