//! Runs the same server as the web version, on the loopback interface, for
//! the lifetime of the window.
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use anyhow::{Context, Result, anyhow};

const START_TIMEOUT: Duration = Duration::from_secs(90);
const LOG_LIMIT: u64 = 5 * 1024 * 1024;

pub struct Launch {
    pub program: PathBuf,
    pub interface: PathBuf,
    pub data: PathBuf,
    pub log: PathBuf,
    pub threads: usize,
    pub port: Option<u16>,
}

pub struct Engine {
    child: Child,
    pub port: u16,
    secret: String,
}

fn secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| anyhow!("aléa système indisponible : {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn open_log(path: &Path) -> Result<File> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() > LOG_LIMIT) {
        fs::rename(path, path.with_extension("ancien.log"))?;
    }
    Ok(OpenOptions::new().create(true).append(true).open(path)?)
}

impl Engine {
    /// Starts the engine and waits for its port. `stopped` runs once when its
    /// output ends, whether it was asked to stop or not.
    pub fn start(launch: &Launch, stopped: impl FnOnce() + Send + 'static) -> Result<Self> {
        let secret = secret()?;
        let mut log = open_log(&launch.log).context("journal du moteur")?;
        let mut command = Command::new(&launch.program);
        command
            .env("GAZFLOW_WINDOW_SECRET", &secret)
            .env("GAZFLOW_STATIC_DIR", &launch.interface)
            .env("GAZFLOW_DATA_DIR", &launch.data)
            .env("GAZFLOW_DB_PATH", launch.data.join("scenarios.db"))
            .env("GAZFLOW_PORT", launch.port.unwrap_or(0).to_string())
            .env("GAZFLOW_MAX_THREADS", launch.threads.to_string())
            .env("OMP_NUM_THREADS", "1")
            .env("OPENBLAS_NUM_THREADS", "1")
            .env("MKL_NUM_THREADS", "1")
            .env("NO_COLOR", "1")
            .env("RUST_LOG", "info")
            // Variables of a server installed on the same machine do not apply here.
            .env_remove("GAZFLOW_ACCESS_FILE")
            .env_remove("GAZFLOW_CPU_HOST_CAPACITY")
            .env_remove("RAYON_NUM_THREADS")
            .current_dir(&launch.data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log.try_clone()?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command
            .spawn()
            .with_context(|| format!("lancement de {}", launch.program.display()))?;
        let output = child.stdout.take().context("sortie du moteur")?;
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line);
                if let Some(port) = line.trim().strip_prefix("GAZFLOW_READY ") {
                    let _ = send.send(port.parse::<u16>());
                }
                let _ = writeln!(log, "{}", line.trim_end());
            }
            drop(send);
            stopped();
        });
        // From here a failure drops the engine, which stops the child.
        let mut engine = Self {
            child,
            port: 0,
            secret,
        };
        engine.port = match receive.recv_timeout(START_TIMEOUT) {
            Ok(port) => port.context("port annoncé par le moteur")?,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let status = engine.child.wait()?;
                return Err(anyhow!("le moteur s'est arrêté au démarrage ({status})"));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err(anyhow!("le moteur ne répond pas"));
            }
        };
        Ok(engine)
    }

    /// Address that gives the window its session, then opens the interface.
    pub fn entrance(&self) -> String {
        format!("http://127.0.0.1:{}/window/{}", self.port, self.secret)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Closing stdin asks for the stop. Kill covers an engine that hangs.
        drop(self.child.stdin.take());
        for _ in 0..40 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
