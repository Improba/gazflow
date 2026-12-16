use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use gazflow_server::api;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    tracing::info!("GazFlow backend starting…");

    let data_dir = Path::new("dat");
    fs::create_dir_all(data_dir).context("préparer le répertoire des réseaux et des études")?;
    let available_datasets = discover_available_datasets(data_dir)?;
    tracing::info!(?available_datasets, "Catalogue des réseaux installés");

    let db_path = std::env::var("GAZFLOW_DB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| data_dir.join("scenarios.db"));
    let scenario_repo = gazflow_server::store::ScenarioRepo::open(Some(&db_path))?;
    tracing::info!("Persistance scénarios : {:?}", db_path);

    let app = api::create_v2_router(
        available_datasets,
        data_dir.to_path_buf(),
        api::max_concurrent_simulations_from_env(),
        scenario_repo,
    );

    let port = std::env::var("GAZFLOW_PORT")
        .map_or_else(|_| Ok(3001), |port| port.parse::<u16>())
        .context("GAZFLOW_PORT doit être un port TCP valide")?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(
        "API disponible sur http://localhost:{}",
        listener.local_addr()?.port()
    );
    axum::serve(listener, app).await?;

    Ok(())
}

fn discover_available_datasets(data_dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut datasets: Vec<String> = fs::read_dir(data_dir)
        .with_context(|| format!("lecture du dossier datasets {data_dir:?}"))?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| {
            if !name.starts_with("GasLib-") || !name.ends_with(".net") || name.contains("-v") {
                return None;
            }
            let dataset_id = name.trim_end_matches(".net").to_string();
            let suffix = dataset_id.strip_prefix("GasLib-")?;
            if suffix.chars().all(|c| c.is_ascii_digit()) {
                Some(dataset_id)
            } else {
                None
            }
        })
        .collect();

    datasets.sort_by_key(|dataset_id| {
        dataset_id
            .trim_start_matches("GasLib-")
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    });
    datasets.dedup();
    Ok(datasets)
}
