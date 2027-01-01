//! Interactive and queued studies share a conservative worker budget.
//! Local mode sizes the pools. Managed mode also enforces CPU time through
//! the launcher's inherited cgroup quota. Neither mode pins CPUs.
mod ceiling;

#[cfg(target_os = "linux")]
use anyhow::Context;
use anyhow::{Result, ensure};
#[cfg(target_os = "linux")]
use std::mem::size_of_val;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::{env, num::NonZeroUsize, process::Command};

const NATIVE: [&str; 3] = ["OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"];

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Plan {
    pub workers: usize,
    pub slots: usize,
    pub rayon: usize,
}

/// One reservation for the shared Rayon pool and concurrent studies. Native
/// libraries run on one thread within the active worker's reservation.
fn split(
    budget: usize,
    maximum: Option<NonZeroUsize>,
    requested_slots: usize,
    requested_rayon: Option<usize>,
) -> Plan {
    let workers = maximum.map_or(budget, |n| n.get().min(budget));
    let slots = workers.min(requested_slots.max(1));
    let rayon = requested_rayon.unwrap_or(workers).clamp(1, workers / slots);
    Plan {
        workers,
        slots,
        rayon,
    }
}

/// Sizes the pools of a machine or container used without the quota launcher.
fn local_plan(
    available: usize,
    maximum: Option<NonZeroUsize>,
    requested_slots: usize,
    requested_rayon: Option<usize>,
) -> Plan {
    split(
        ceiling::local_workers(available),
        maximum,
        requested_slots,
        requested_rayon,
    )
}

/// Splits a quota already enforced by the launcher, given the host capacity.
#[cfg(target_os = "linux")]
fn managed_plan(
    affinity: usize,
    quota: Option<f64>,
    host: f64,
    maximum: Option<NonZeroUsize>,
    requested_slots: usize,
    requested_rayon: usize,
) -> Result<Plan> {
    ensure!(affinity > 0, "empty CPU affinity");
    ensure!(
        quota.is_none_or(|q| q.is_finite() && q > 0.0),
        "invalid CPU quota"
    );
    ensure!(host.is_finite() && host > 0.0, "invalid host capacity");
    let cap = ceiling::quota(host);
    // The launcher measured host capacity before imposing the quota.
    // A wide affinity mask still lets Linux schedule on any allowed CPU.
    let quota = quota
        .filter(|&q| q <= cap)
        .context("inherited CPU quota missing or above the declared host budget")?;
    let budget = ((affinity as f64).min(quota) as usize).max(1);
    Ok(split(
        budget,
        maximum,
        requested_slots,
        Some(requested_rayon),
    ))
}

#[cfg(target_os = "linux")]
fn quota(root: &Path, mut group: &Path) -> Result<Option<f64>> {
    use std::{fs, io::ErrorKind};
    let mut limit: Option<f64> = None;
    loop {
        match fs::read_to_string(group.join("cpu.max")) {
            Ok(raw) => {
                let mut fields = raw.split_whitespace();
                let maximum = fields.next().context("missing CPU quota")?;
                let period = fields
                    .next()
                    .context("missing CPU period")?
                    .parse::<u64>()?;
                ensure!(period > 0 && fields.next().is_none(), "invalid CPU period");
                if maximum != "max" {
                    let maximum = maximum.parse::<u64>()?;
                    ensure!(maximum > 0, "invalid CPU quota");
                    let value = maximum as f64 / period as f64;
                    limit = Some(limit.map_or(value, |old| old.min(value)));
                }
            }
            // The real hierarchy root and groups without the CPU controller
            // have no cpu.max. Still check the parent limits.
            Err(error) if error.kind() == ErrorKind::NotFound && group.is_dir() => {}
            Err(error) => return Err(error.into()),
        }
        if group == root {
            return Ok(limit);
        }
        group = group.parent().context("unknown cgroup hierarchy")?;
    }
}

#[cfg(target_os = "linux")]
fn affinity() -> Result<Vec<usize>> {
    // SAFETY: the kernel writes the calling thread's affinity into a full-size
    // initialized cpu_set_t. CPU_ISSET only receives representable indices.
    let mut mask = unsafe { std::mem::zeroed::<libc::cpu_set_t>() };
    if unsafe { libc::sched_getaffinity(0, size_of_val(&mask), &mut mask) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((0..libc::CPU_SETSIZE as usize)
        .filter(|&id| unsafe { libc::CPU_ISSET(id, &mask) })
        .collect())
}

/// Reads a thread count. An empty value, as produced by Compose, means unset.
fn thread_limit(raw: Option<&str>) -> Result<Option<NonZeroUsize>> {
    match raw.map(str::trim).filter(|raw| !raw.is_empty()) {
        None => Ok(None),
        Some(raw) => raw.parse().map(Some).map_err(|_| {
            anyhow::anyhow!("GAZFLOW_MAX_THREADS doit être un entier strictement positif")
        }),
    }
}

/// Restarts once with single-threaded native libraries, before creating any
/// Rust workers. Avoid process-wide environment mutation on a live runtime.
fn isolate_native_threads() -> Result<()> {
    if NATIVE
        .iter()
        .all(|key| env::var(*key).as_deref() == Ok("1"))
    {
        return Ok(());
    }
    let program = if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        env::current_exe()?
    };
    let mut command = Command::new(program);
    command
        .args(env::args_os().skip(1))
        .envs(NATIVE.map(|key| (key, "1")));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec().into())
    }
    #[cfg(not(unix))]
    {
        // Windows cannot replace a running image. Standard streams are inherited.
        let status = command.status()?;
        std::process::exit(status.code().unwrap_or(1));
    }
}

#[cfg(target_os = "linux")]
fn managed(
    declared: f64,
    maximum: Option<NonZeroUsize>,
    slots: usize,
    rayon: Option<usize>,
) -> Result<(Plan, usize)> {
    use std::fs;
    let root = Path::new("/sys/fs/cgroup");
    ensure!(
        root.join("cgroup.controllers").is_file(),
        "cgroup v2 required"
    );
    let membership = fs::read_to_string("/proc/self/cgroup")?;
    let path = membership
        .lines()
        .find_map(|line| line.strip_prefix("0::/"))
        .context("missing cgroup v2 membership")?;
    ensure!(
        Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_))),
        "hidden cgroup ancestors"
    );
    let limit = quota(root, &root.join(path))?;
    let ids = affinity()?;
    let plan = managed_plan(
        ids.len(),
        limit,
        declared,
        maximum,
        slots,
        rayon.unwrap_or(4),
    )?;
    ensure!(affinity()? == ids, "CPU affinity changed during startup");
    Ok((plan, ids.len()))
}

#[cfg(not(target_os = "linux"))]
fn managed(_: f64, _: Option<NonZeroUsize>, _: usize, _: Option<usize>) -> Result<(Plan, usize)> {
    anyhow::bail!("CPU enforcement requires Linux cgroup v2")
}

fn reserve() -> Result<Plan> {
    isolate_native_threads()?;
    let declared = env::var_os("GAZFLOW_CPU_HOST_CAPACITY")
        .map(|v| v.to_string_lossy().parse::<f64>())
        .transpose()?;
    let maximum = thread_limit(env::var("GAZFLOW_MAX_THREADS").ok().as_deref())?;
    let requested = env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0);
    let slots = gazflow_server::api::max_concurrent_simulations_from_env();
    // The standard library combines affinity with cgroup v1 or v2 quotas.
    let available = std::thread::available_parallelism()?.get();
    let (allocation, affinity_count) = match declared {
        Some(host) => managed(host, maximum, slots, requested)?,
        None => {
            #[cfg(target_os = "linux")]
            let count = affinity().map_or(available, |ids| ids.len());
            #[cfg(not(target_os = "linux"))]
            let count = available;
            (local_plan(available, maximum, slots, requested), count)
        }
    };
    rayon::ThreadPoolBuilder::new()
        .num_threads(allocation.rayon)
        .build_global()?;
    ensure!(
        rayon::current_num_threads() == allocation.rayon,
        "invalid Rayon pool"
    );
    let mode = if declared.is_some() { "quota" } else { "local" };
    tracing::info!(
        workers = allocation.workers,
        slots = allocation.slots,
        rayon = allocation.rayon,
        affinity_count,
        available,
        maximum = ?maximum,
        declared = ?declared,
        mode = ?mode,
        "Budget CPU vérifié"
    );
    Ok(allocation)
}

/// Returns a plan without any slot when the budget cannot be established.
pub(super) fn allocate() -> Plan {
    reserve().unwrap_or_else(|error| {
        tracing::warn!(%error, "Calculs suspendus, vérifier le budget CPU");
        Plan::default()
    })
}

#[cfg(test)]
mod tests;
