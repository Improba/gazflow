use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, ensure};
use gazflow_server::api;
use gazflow_study::{tube, vessel};
use serde::{Serialize, de::DeserializeOwned};
use tracing_subscriber::EnvFilter;

mod cpu_budget;
mod shift;
mod stock;

const HELP: &str = "GazFlow | Études de réseau gazier

  gazflow-back                       Démarrer le service HTTP
                                     Calcul local et serveur, 4 fils au maximum,
                                     moitié des processeurs visibles, minimum 1.
                                     GAZFLOW_MAX_THREADS peut réduire ce plafond.
  gazflow-back run fichier.json      Calculer une étude locale
  gazflow-back run -                 Lire la même étude sur l’entrée standard
  gazflow-back stock fichier.json    Rétablir le stock à l’horizon et vérifier
                                     sur un pas plus fin, ou stock - sur stdin
                                     Réseau inclus, 64 Mio maximum
  gazflow-back vessel fichier.json    Comparer les modèles de décharge de cuve
                                     ou vessel - sur stdin, 16 Kio maximum
  gazflow-back tube fichier.json      Étudier un tube isolé rempli d’azote
                                     ou tube - sur stdin, 16 Kio maximum
  gazflow-back replay-shift étude.json journal.sqlite [actions]
                                     Rejouer une surveillance synthétique
                                     ou reprendre après la coupure indiquée
  gazflow-back backup source copie   Sauvegarder la base
  gazflow-back restore copie cible   Restaurer une sauvegarde

Pilotage hors ligne (stock)
  Entrée JSON avec network, template, request et verification_max_seconds.
  Cible initiale par défaut ou request.target_stock_kg. Pour une révision
  des soutirages futurs, joindre previous_program.
  0  Programme accepté après les deux rejeux, lire planning.program
  3  Programme refusé, consulter reason et verification
  2  Entrée refusée, voir stderr
  1  Calcul indisponible ou erreur interne, voir stderr

Calcul hors ligne (run, catalogue dat/ du dossier courant ou GAZFLOW_DATA_DIR)
  Entrée JSON gazflow-calculation/v1, 2 Mio maximum. Utiliser l’export
  de l’interface avec la même révision du réseau et la même nomination.
  steady calcule le régime stationnaire. nova exige nlp-ipopt.
  transient simule une évolution avec request.delivery égal à batch.
  Aucune lecture des études du serveur. Mode protégé exclu.

  Résultat JSON sur stdout, avec rejeu hydraulique si nomination vérifiée.
  0  Calcul convergé ou nomination vérifiée. Vérifier les limites de pression.
  3  Calcul mal posé, interrompu, non convergé ou aucun point vérifié
  4  Impossibilité démontrée
  2  Entrée refusée, voir stderr
  1  Calcul indisponible ou erreur interne, voir stderr";

fn main() -> anyhow::Result<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if let Some(command) = args.next() {
        match command.to_str() {
            Some("--help" | "-h") => {
                println!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            Some(mode @ ("run" | "vessel" | "tube" | "stock")) => {
                let Some(path) = args.next().filter(|_| args.next().is_none()) else {
                    eprintln!("Usage : gazflow-back {mode} fichier.json | gazflow-back {mode} -");
                    return Ok(ExitCode::from(2));
                };
                return run(Path::new(&path), mode);
            }
            Some("replay-shift") => {
                let input = args.next().context("étude de surveillance manquante")?;
                let journal = args.next().context("journal de surveillance manquant")?;
                let until = args
                    .next()
                    .map(|n| n.to_string_lossy().parse::<usize>())
                    .transpose()?;
                ensure!(args.next().is_none(), "arguments surnuméraires");
                ensure!(
                    std::env::var_os("GAZFLOW_ACCESS_FILE").is_none(),
                    "mode protégé, utiliser le service authentifié"
                );
                ensure!(
                    cpu_budget::allocate().slots > 0,
                    "calcul suspendu, vérifier le budget CPU"
                );
                shift::run(Path::new(&input), Path::new(&journal), until)?;
                return Ok(ExitCode::SUCCESS);
            }
            Some("backup" | "restore") => {}
            _ => {
                eprintln!("Commande inconnue. Utiliser gazflow-back --help");
                return Ok(ExitCode::from(2));
            }
        }
        let first = args.next().context("chemin source manquant")?;
        let second = args.next().context("chemin de destination manquant")?;
        ensure!(args.next().is_none(), "arguments surnuméraires");
        let manifest = if command == "backup" {
            gazflow_server::store::backup_database(Path::new(&first), Path::new(&second))
        } else {
            gazflow_server::store::restore_database(Path::new(&first), Path::new(&second))
        }?;
        println!("{}", serde_json::to_string_pretty(&manifest)?);
        return Ok(ExitCode::SUCCESS);
    }

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    // Reserve before Tokio creates its I/O and blocking workers.
    let budget = cpu_budget::allocate();
    tokio::runtime::Builder::new_multi_thread()
        // These threads only wait for I/O. Studies run in the reserved slots.
        .worker_threads(budget.workers.clamp(1, 4))
        .enable_all()
        .build()?
        .block_on(serve(budget.slots))?;
    Ok(ExitCode::SUCCESS)
}

fn run(path: &Path, mode: &str) -> anyhow::Result<ExitCode> {
    let (limit, label) = match mode {
        "stock" => (64 * 1024 * 1024, "64 Mio"),
        "run" => (2 * 1024 * 1024, "2 Mio"),
        _ => (16 * 1024, "16 Kio"),
    };
    ensure!(
        std::env::var_os("GAZFLOW_ACCESS_FILE").is_none(),
        "mode protégé, utiliser le service authentifié"
    );
    // The CPU guard can re-exec the process. Do not consume stdin before it.
    ensure!(
        cpu_budget::allocate().slots > 0,
        "calcul suspendu, vérifier le budget CPU"
    );
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        match fs::File::open(path) {
            Ok(file) => Box::new(file),
            Err(error) => {
                eprintln!("Ouverture du fichier de calcul impossible ({error})");
                return Ok(ExitCode::from(2));
            }
        }
    };
    let mut bytes = Vec::new();
    if let Err(error) = input.take((limit + 1) as u64).read_to_end(&mut bytes) {
        eprintln!("Lecture du calcul impossible ({error})");
        return Ok(ExitCode::from(2));
    }
    if bytes.len() > limit {
        eprintln!("Le fichier de calcul dépasse {label}");
        return Ok(ExitCode::from(2));
    }
    match mode {
        "stock" => return stock::run(&bytes),
        "vessel" => return run_isolated(&bytes, vessel::Study::compare),
        "tube" => return run_isolated(&bytes, |study: tube::Study| study.solve()),
        _ => {}
    }
    let dir = data_dir();
    let datasets = discover_available_datasets(&dir)?;
    let (code, body) = api::run_offline(&bytes, dir, datasets);
    if matches!(code, 1 | 2) {
        eprintln!("{body}");
    } else {
        writeln!(io::stdout().lock(), "{body}")?;
    }
    Ok(ExitCode::from(code))
}

fn run_isolated<S: DeserializeOwned, R: Serialize>(
    bytes: &[u8],
    solve: impl FnOnce(S) -> Result<R, gazflow_study::StudyError>,
) -> anyhow::Result<ExitCode> {
    let result = serde_json::from_slice::<S>(bytes)
        .map_err(|error| error.to_string())
        .and_then(|study| solve(study).map_err(|error| error.to_string()));
    match result {
        Ok(report) => {
            writeln!(io::stdout().lock(), "{}", serde_json::to_string(&report)?)?;
            Ok(ExitCode::SUCCESS)
        }
        Err(reason) => {
            eprintln!("{reason}");
            Ok(ExitCode::from(2))
        }
    }
}

/// Catalogue of networks, and default location of the study database.
fn data_dir() -> PathBuf {
    std::env::var_os("GAZFLOW_DATA_DIR").map_or_else(|| "dat".into(), PathBuf::from)
}

async fn serve(slots: usize) -> anyhow::Result<()> {
    let access = std::env::var_os("GAZFLOW_ACCESS_FILE")
        .map(|path| {
            api::AccessConfig::from_file(Path::new(&path))
                .context("configuration de GAZFLOW_ACCESS_FILE")
        })
        .transpose()?;

    tracing::info!("GazFlow backend starting…");

    let data_dir = data_dir();
    fs::create_dir_all(&data_dir).context("préparer le répertoire des réseaux et des études")?;
    let available_datasets = discover_available_datasets(&data_dir)?;
    tracing::info!(?available_datasets, "Catalogue des réseaux installés");

    let db_path = std::env::var_os("GAZFLOW_DB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("scenarios.db"));
    let scenario_repo = gazflow_server::store::ScenarioRepo::open(Some(&db_path))?;
    tracing::info!("Persistance scénarios : {:?}", db_path);

    let protected = access.is_some();
    let window = std::env::var("GAZFLOW_WINDOW_SECRET").ok();
    ensure!(
        window.as_ref().is_none_or(|secret| secret.len() >= 32),
        "secret de fenêtre trop court"
    );
    ensure!(
        !(protected && window.is_some()),
        "mode protégé incompatible avec l'application de bureau"
    );
    let mut app =
        api::create_service_router(available_datasets, data_dir, slots, scenario_repo, access)?;
    if let Some(dir) = std::env::var_os("GAZFLOW_STATIC_DIR") {
        let dir = PathBuf::from(dir);
        ensure!(
            dir.join("index.html").is_file(),
            "interface absente de GAZFLOW_STATIC_DIR"
        );
        app = api::with_interface(app, &dir);
    }
    tracing::info!(protected, "Mode d'accès aux études");

    let port = std::env::var("GAZFLOW_PORT")
        .map_or_else(|_| Ok(3001), |port| port.parse::<u16>())
        .context("GAZFLOW_PORT doit être un port TCP valide")?;
    // Check access policy and arguments first. Maintenance commands never need the digest.
    if !api::prepare_job_identity() {
        tracing::warn!("Empreinte binaire indisponible, file durable inaccessible");
    }
    let listener = if let Some(secret) = window {
        app = api::for_window(app, secret);
        listen_for_window(port).await?
    } else {
        tokio::net::TcpListener::bind(("0.0.0.0", port)).await?
    };
    tracing::info!(
        "API disponible sur http://localhost:{}",
        listener.local_addr()?.port()
    );
    axum::serve(listener, app).await?;

    Ok(())
}

/// Listens on the loopback interface only and lives as long as its window.
async fn listen_for_window(port: u16) -> anyhow::Result<tokio::net::TcpListener> {
    let local = std::net::Ipv4Addr::LOCALHOST;
    // The usual port keeps the browser storage. Any free port is acceptable.
    let listener = match tokio::net::TcpListener::bind((local, port)).await {
        Ok(listener) => listener,
        Err(_) => tokio::net::TcpListener::bind((local, 0)).await?,
    };
    println!("GAZFLOW_READY {}", listener.local_addr()?.port());
    // The desktop shell holds the other end of stdin. Its end, even abrupt,
    // stops this process. SQLite and the job queue recover from an interruption.
    std::thread::spawn(|| {
        let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
        std::process::exit(0);
    });
    Ok(listener)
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
