//! Interactive and queued studies share a worker budget. Local mode only sizes
//! the pools. In managed mode the launcher splits the host budget across
//! cgroups and the inherited quota limits CPU time. Neither mode pins CPUs.
use anyhow::{Context, Result, ensure};
#[cfg(target_os = "linux")]
use std::mem::size_of_val;
#[cfg(target_os = "linux")]
use std::path::Path;

#[derive(Debug, Default)]
struct Plan {
    workers: usize,
    slots: usize,
    rayon: usize,
}

fn plan(
    affinity: usize,
    quota: Option<f64>,
    reserved_from: Option<f64>,
    requested_slots: usize,
    requested_rayon: usize,
) -> Result<Plan> {
    ensure!(affinity > 0, "empty CPU affinity");
    ensure!(
        quota.is_none_or(|q| q.is_finite() && q > 0.0),
        "invalid CPU quota"
    );
    let available = (affinity as f64).min(quota.unwrap_or(f64::INFINITY));
    let host = reserved_from.unwrap_or(available);
    ensure!(host.is_finite() && host > 0.0, "invalid host capacity");
    let cap = if host < 2.0 {
        host / 2.0
    } else {
        (host / 2.0).floor().min(4.0)
    };
    let workers = if reserved_from.is_some() {
        // The launcher measured host capacity before imposing the quota.
        // A wide affinity mask still lets Linux schedule on any allowed CPU.
        ensure!(
            quota.is_some_and(|q| q <= cap),
            "inherited CPU quota missing or above the declared host budget"
        );
        (available as usize).max(1)
    } else {
        // Without an externally enforced fractional quota, affinity alone cannot
        // reserve half of a single CPU. Keep reads available without a solver.
        cap as usize
    };
    let slots = workers.min(requested_slots.max(1));
    let rayon = requested_rayon.max(1).min(workers / slots.max(1));
    Ok(Plan {
        workers,
        slots,
        rayon,
    })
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

#[cfg(target_os = "linux")]
fn reserve() -> Result<Plan> {
    use std::{env, fs, os::unix::process::CommandExt, process::Command};

    // Re-exec once with single-threaded native libraries, before creating any
    // Rust workers. Avoid process-wide environment mutation on a live runtime.
    let native = ["OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"];
    if native
        .iter()
        .any(|key| env::var(*key).as_deref() != Ok("1"))
    {
        return Err(Command::new("/proc/self/exe")
            .args(env::args_os().skip(1))
            .envs(native.map(|key| (key, "1")))
            .exec()
            .into());
    }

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
    let declared = env::var_os("GAZFLOW_CPU_HOST_CAPACITY")
        .map(|v| v.to_string_lossy().parse::<f64>())
        .transpose()?;
    let requested = env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(4);
    let allocation = plan(
        ids.len(),
        limit,
        declared,
        gazflow_server::api::max_concurrent_simulations_from_env(),
        requested,
    )?;
    ensure!(
        allocation.workers > 0,
        "fractional CPU quota and host capacity declaration required"
    );
    rayon::ThreadPoolBuilder::new()
        .num_threads(allocation.rayon)
        .build_global()?;
    ensure!(
        rayon::current_num_threads() == allocation.rayon,
        "invalid Rayon pool"
    );
    ensure!(affinity()? == ids, "CPU affinity changed during startup");
    let mode = if declared.is_some() { "quota" } else { "local" };
    tracing::info!(
        workers = allocation.workers,
        slots = allocation.slots,
        rayon = allocation.rayon,
        affinity_count = ids.len(),
        quota = ?limit,
        declared = ?declared,
        mode = ?mode,
        "Budget CPU vérifié"
    );
    Ok(allocation)
}

#[cfg(not(target_os = "linux"))]
fn reserve() -> Result<Plan> {
    anyhow::bail!("CPU enforcement requires Linux cgroup v2")
}

pub(super) fn simulation_slots() -> usize {
    match reserve() {
        Ok(plan) => plan.slots,
        Err(error) => {
            tracing::warn!(%error, "Calculs suspendus, vérifier le budget CPU");
            0
        }
    }
}

#[cfg(test)]
mod tests;
