"""One bounded Compose backend command, with the CPU reserve computed on Linux first."""
import argparse
from contextlib import contextmanager
import errno
import json
import math
import os
from pathlib import Path
import socket
import subprocess
import sys

NATIVE = ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def quotas(root, relative):
    require(not relative.startswith("/") and ".." not in Path(relative).parts,
            "Hiérarchie cgroup masquée")
    group = root / relative
    limits = []
    while True:
        require(group.is_dir(), "Groupe CPU invisible")
        try:
            maximum, period = (group / "cpu.max").read_text().split()
        except FileNotFoundError:
            pass  # The host hierarchy root has no cpu.max.
        else:
            require(int(period) > 0, "Période invalide")
            if maximum != "max":
                require(int(maximum) > 0, "Quota invalide")
                limits.append(int(maximum) / int(period))
        if group == root:
            return limits
        group = group.parent


def observe():
    root = Path("/sys/fs/cgroup")
    require(sys.platform == "linux" and (root / "cgroup.controllers").is_file(),
            "Linux avec cgroup v2 requis")
    groups = Path("/proc/self/cgroup").read_text().splitlines()
    relative, = [line[4:] for line in groups if line.startswith("0::/")]
    # Use one hardware thread per physical core before taking siblings.
    physical = {}
    siblings = []
    for cpu in sorted(os.sched_getaffinity(0)):
        topology = Path(f"/sys/devices/system/cpu/cpu{cpu}/topology")
        core = tuple((topology / name).read_text() for name in ("physical_package_id", "core_id"))
        if core in physical:
            siblings.append(cpu)
        else:
            physical[core] = cpu
    return [*physical.values(), *siblings], quotas(root, relative)


def allocation(capacity):
    require(0 < capacity < math.inf, "Capacité hôte invalide")
    return min(4, int(capacity / 2)) if capacity >= 2 else math.floor(50000 * capacity) / 100000


def shares(capacity):
    # Split the existing cap. One worker cannot service two independent jobs.
    cap = allocation(capacity)
    if cap < 2:
        return (cap,)
    return ((cap + 1) // 2, cap // 2)


def share_limit(capacity, part):
    parts = shares(capacity)
    require(0 <= part < len(parts), "Part CPU indisponible")
    return parts[part]


def allocate(ids, limits, workers, scenarios, threads, part=0):
    require(min(workers, scenarios, threads) > 0, "Demande invalide")
    capacity = min([len(ids), *limits])
    quota = min(workers, share_limit(capacity, part))
    require(quota >= .01, "Quota demandé inférieur au minimum Docker")
    count = max(1, int(quota))
    slots = min(scenarios, count)
    env = {**dict.fromkeys(NATIVE, "1"), "CARGO_BUILD_JOBS": str(min(2, count)),
           "RUST_TEST_THREADS": "1", "GAZFLOW_CPU_HOST_CAPACITY": str(capacity),
           "GAZFLOW_CPU_SHARE": str(part), "GAZFLOW_CPU_QUOTA": str(quota),
           "GAZFLOW_MAX_CONCURRENT_SIMULATIONS": str(slots),
           "RAYON_NUM_THREADS": str(min(threads, count // slots))}
    return {"cpus": quota, "environment": env}


def verify(ids, limits, env):
    quota = float(env["GAZFLOW_CPU_QUOTA"])
    cap = share_limit(float(env["GAZFLOW_CPU_HOST_CAPACITY"]), int(env["GAZFLOW_CPU_SHARE"]))
    require(limits and .01 <= min(limits) == quota <= cap, "Quota CPU réel incompatible")
    count = max(1, int(quota))
    require(len(ids) >= count, "Processeurs accessibles insuffisants")
    slots = int(env["GAZFLOW_MAX_CONCURRENT_SIMULATIONS"])
    rayon = int(env["RAYON_NUM_THREADS"])
    require(min(slots, rayon) > 0 and slots * rayon <= count
            and 0 < int(env["CARGO_BUILD_JOBS"]) <= count and env["RUST_TEST_THREADS"] == "1"
            and all(env[key] == "1" for key in NATIVE), "Groupes de calcul hors budget")


@contextmanager
def available_share(capacity):
    # Concurrent launches pick different Docker names, even across checkouts.
    # Docker still owns each name if the launcher dies before the container.
    for part in range(len(shares(capacity))):
        name = f"gazflow-backend-cpu-v2-{part}"
        with socket.socket(socket.AF_UNIX) as slot:
            try:
                slot.bind("\0" + name)
            except OSError as error:
                if error.errno == errno.EADDRINUSE:
                    continue
                raise
            yield part, name
            return
    raise ValueError("Toutes les parts CPU sont utilisées")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--show", action="store_true", help="Print the override without starting Docker")
    parser.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--service-ports", action="store_true")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--scenarios", type=int, default=1)
    parser.add_argument("--threads", type=int, default=4)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    ids, limits = observe()
    if args.inside:
        verify(ids, limits, os.environ)
        print(f"CPU du conteneur {ids}, quotas {limits}", file=sys.stderr, flush=True)
        os.execvp(command[0], command)

    def override(part):
        back = allocate(ids, limits, args.workers, args.scenarios, args.threads, part)
        return json.dumps({"services": {"back": back}})

    print(f"CPU accessibles {ids}, quotas hérités {limits}", file=sys.stderr)
    if args.show:
        print(override(0))
        return 0
    require(command, "Commande backend manquante")
    root = Path(__file__).resolve().parents[2]
    base = ["docker", "compose", "-f", "docker-compose.yml"]
    compose = [*base, "-f", "-", "run", "--rm", "--no-deps", "--pull", "never", "-T"]
    if args.service_ports:
        compose.append("--service-ports")
    with available_share(min([len(ids), *limits])) as (part, name):
        plan = override(part)
        print(f"{name} {plan}", file=sys.stderr, flush=True)
        compose += ["--name", name, "back", "python3", "-B", "/app/scripts/cpu/budget.py",
                    "--inside", "--", *command]
        # Builds run outside the service's cgroup. Require an existing local image.
        config = json.loads(subprocess.check_output([*base, "config", "--format", "json"], cwd=root))
        image = config["services"]["back"].get("image") or config["name"] + "-back"
        subprocess.run(["docker", "image", "inspect", image], stdout=subprocess.DEVNULL, check=True)
        return subprocess.run(compose, cwd=root, input=plan, text=True).returncode


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Lancement refusé, {error}")
