use crate::backend;
use crate::backup::{self, BackupEntry, BackupListResponse, RestoreResult};
use crate::config::{load_or_create_settings, AppSettings, random_hex};
use crate::job_object::JobObject;
use crate::paths::{find_backend_jar, find_java_executable, find_postgres_bin_dir, AppDirectories};
use crate::postgres;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupStatePayload {
    pub phase: String,
    pub message: String,
    pub error: Option<String>,
    pub backend_url: Option<String>,
}

pub struct RuntimeState {
    pub phase: String,
    pub message: String,
    pub error: Option<String>,
    pub backend_port: Option<u16>,
    pub setup_token: String,
    pub shutdown_token: String,
    pub directories: Option<AppDirectories>,
    pub settings: Option<AppSettings>,
    pub pg_bin_dir: Option<PathBuf>,
    pub java_exe: Option<PathBuf>,
    pub jar_path: Option<PathBuf>,
    pub pg_child: Option<Child>,
    pub pg_port: Option<u16>,
    pub backend_child: Option<Child>,
    pub job_object: Option<JobObject>,
}

impl RuntimeState {
    pub fn new() -> Self {
        Self {
            phase: "initializing".to_string(),
            message: "Preparing application workspace…".to_string(),
            error: None,
            backend_port: None,
            setup_token: random_hex(32),
            shutdown_token: random_hex(32),
            directories: None,
            settings: None,
            pg_bin_dir: None,
            java_exe: None,
            jar_path: None,
            pg_child: None,
            pg_port: None,
            backend_child: None,
            job_object: None,
        }
    }

    pub fn payload(&self) -> StartupStatePayload {
        StartupStatePayload {
            phase: self.phase.clone(),
            message: self.message.clone(),
            error: self.error.clone(),
            backend_url: self
                .backend_port
                .map(|port| format!("http://127.0.0.1:{port}")),
        }
    }
}

pub struct ManagedAppState {
    pub runtime: Arc<Mutex<RuntimeState>>,
    pub shutdown_started: Arc<AtomicBool>,
    pub backup_busy: Arc<AtomicBool>,
}

impl ManagedAppState {
    pub fn new() -> Self {
        Self {
            runtime: Arc::new(Mutex::new(RuntimeState::new())),
            shutdown_started: Arc::new(AtomicBool::new(false)),
            backup_busy: Arc::new(AtomicBool::new(false)),
        }
    }
}

struct BusyGuard(Arc<AtomicBool>);

impl BusyGuard {
    fn acquire(flag: &Arc<AtomicBool>) -> Result<Self, String> {
        if flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("A backup or restore operation is already in progress.".to_string());
        }
        Ok(Self(Arc::clone(flag)))
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn update_and_emit(app: &AppHandle, shared: &Arc<Mutex<RuntimeState>>, phase: &str, message: &str, error: Option<String>) {
    let payload = {
        let mut guard = shared.lock().expect("runtime state lock poisoned");
        guard.phase = phase.to_string();
        guard.message = message.to_string();
        guard.error = error;
        guard.payload()
    };
    let _ = app.emit("startup-state-changed", payload);
}

pub fn spawn_startup(app: AppHandle, shared: Arc<Mutex<RuntimeState>>) {
    thread::spawn(move || {
        if let Err(err) = run_startup(&app, &shared) {
            stop_children(&shared);
            update_and_emit(
                &app,
                &shared,
                "error",
                "Application startup failed",
                Some(err),
            );
        }
    });
}

fn run_startup(app: &AppHandle, shared: &Arc<Mutex<RuntimeState>>) -> Result<(), String> {
    update_and_emit(app, shared, "initializing", "Preparing application data directories…", None);

    let app_local_data = app.path().app_local_data_dir().ok();
    let dirs = AppDirectories::resolve_and_create(app_local_data)?;
    let resource_dir = app.path().resource_dir().ok();

    let mut settings = load_or_create_settings(&dirs.config)?;
    let job = JobObject::new()?;

    let pg_bin_dir = find_postgres_bin_dir(resource_dir.as_deref())?;
    let java_exe = find_java_executable(resource_dir.as_deref())?;
    let jar_path = find_backend_jar(resource_dir.as_deref())?;

    {
        let mut guard = shared.lock().expect("runtime state lock poisoned");
        guard.directories = Some(dirs.clone());
        guard.pg_bin_dir = Some(pg_bin_dir.clone());
        guard.java_exe = Some(java_exe.clone());
        guard.jar_path = Some(jar_path.clone());
        guard.job_object = Some(job);
    }

    update_and_emit(app, shared, "starting_database", "Initializing local PostgreSQL database…", None);
    postgres::ensure_cluster_initialized(&pg_bin_dir, &dirs.postgres, &dirs.config, &dirs.logs, &settings)?;

    update_and_emit(app, shared, "starting_database", "Starting local PostgreSQL service…", None);
    let (pg_child, pg_port) = {
        let guard = shared.lock().expect("runtime state lock poisoned");
        let job_ref = guard.job_object.as_ref().ok_or("Job object missing")?;
        postgres::start_postgres(
            &pg_bin_dir,
            &dirs.postgres,
            &dirs.config,
            &dirs.logs,
            &mut settings,
            job_ref,
        )?
    };

    {
        let mut guard = shared.lock().expect("runtime state lock poisoned");
        guard.pg_child = Some(pg_child);
        guard.pg_port = Some(pg_port);
        guard.settings = Some(settings.clone());
    }

    postgres::ensure_database_exists(&pg_bin_dir, pg_port, &settings)?;

    update_and_emit(app, shared, "starting_backend", "Starting inventory & billing service…", None);
    let (setup_token, shutdown_token) = {
        let guard = shared.lock().expect("runtime state lock poisoned");
        (guard.setup_token.clone(), guard.shutdown_token.clone())
    };

    let (backend_child, backend_port) = {
        let guard = shared.lock().expect("runtime state lock poisoned");
        let job_ref = guard.job_object.as_ref().ok_or("Job object missing")?;
        backend::start_backend(
            &java_exe,
            &jar_path,
            &dirs,
            &settings,
            pg_port,
            &setup_token,
            &shutdown_token,
            job_ref,
        )?
    };

    {
        let mut guard = shared.lock().expect("runtime state lock poisoned");
        guard.backend_child = Some(backend_child);
        guard.backend_port = Some(backend_port);
    }

    update_and_emit(app, shared, "ready", "Application ready", None);
    Ok(())
}

pub fn stop_children(shared: &Arc<Mutex<RuntimeState>>) {
    let (backend_child, backend_port, shutdown_token, pg_child, pg_bin_dir, pgdata_dir) = {
        let mut guard = shared.lock().expect("runtime state lock poisoned");
        (
            guard.backend_child.take(),
            guard.backend_port.take(),
            guard.shutdown_token.clone(),
            guard.pg_child.take(),
            guard.pg_bin_dir.clone(),
            guard.directories.as_ref().map(|d| d.postgres.clone()),
        )
    };

    if let Some(child) = backend_child {
        backend::stop_backend(child, backend_port, &shutdown_token);
    }

    if let (Some(child), Some(bin_dir), Some(data_dir)) = (pg_child, pg_bin_dir, pgdata_dir) {
        postgres::stop_postgres(&bin_dir, &data_dir, child);
    }
}

#[tauri::command]
pub fn get_startup_state(state: State<'_, ManagedAppState>) -> StartupStatePayload {
    state
        .runtime
        .lock()
        .expect("runtime state lock poisoned")
        .payload()
}

#[tauri::command]
pub fn get_backend_url(state: State<'_, ManagedAppState>) -> Result<String, String> {
    let guard = state.runtime.lock().expect("runtime state lock poisoned");
    guard
        .backend_port
        .map(|port| format!("http://127.0.0.1:{port}"))
        .ok_or_else(|| "Backend service is not ready yet.".to_string())
}

#[tauri::command]
pub fn get_setup_token(state: State<'_, ManagedAppState>) -> Option<String> {
    let guard = state.runtime.lock().expect("runtime state lock poisoned");
    Some(guard.setup_token.clone())
}

#[tauri::command]
pub fn retry_startup(app: AppHandle, state: State<'_, ManagedAppState>) -> Result<(), String> {
    let should_start = {
        let guard = state.runtime.lock().expect("runtime state lock poisoned");
        guard.phase == "error"
    };
    if should_start {
        spawn_startup(app, Arc::clone(&state.runtime));
    }
    Ok(())
}

fn open_folder_in_explorer(dir: &Path, label: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Could not open {label} folder: {e}"))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = (dir, label);
        Ok(())
    }
}

#[tauri::command]
pub fn open_logs_folder(state: State<'_, ManagedAppState>) -> Result<(), String> {
    let logs_dir = {
        let guard = state.runtime.lock().expect("runtime state lock poisoned");
        guard
            .directories
            .as_ref()
            .map(|d| d.logs.clone())
            .ok_or_else(|| "Logs directory is not initialized yet.".to_string())?
    };
    open_folder_in_explorer(&logs_dir, "logs")
}

#[tauri::command]
pub fn open_backups_folder(state: State<'_, ManagedAppState>) -> Result<(), String> {
    let backups_dir = {
        let guard = state.runtime.lock().expect("runtime state lock poisoned");
        guard
            .directories
            .as_ref()
            .map(|d| d.backups.clone())
            .ok_or_else(|| "Backups directory is not initialized yet.".to_string())?
    };
    open_folder_in_explorer(&backups_dir, "backups")
}

struct RuntimeContext {
    dirs: AppDirectories,
    settings: AppSettings,
    pg_bin_dir: PathBuf,
    pg_port: u16,
    java_exe: PathBuf,
    jar_path: PathBuf,
    setup_token: String,
    shutdown_token: String,
}

fn snapshot_runtime_context(shared: &Arc<Mutex<RuntimeState>>) -> Result<RuntimeContext, String> {
    let guard = shared.lock().expect("runtime state lock poisoned");
    Ok(RuntimeContext {
        dirs: guard
            .directories
            .clone()
            .ok_or_else(|| "Application workspace is not initialized yet.".to_string())?,
        settings: guard
            .settings
            .clone()
            .ok_or_else(|| "Application settings are not loaded yet.".to_string())?,
        pg_bin_dir: guard
            .pg_bin_dir
            .clone()
            .ok_or_else(|| "PostgreSQL binaries are not initialized yet.".to_string())?,
        pg_port: guard
            .pg_port
            .ok_or_else(|| "Local PostgreSQL service is not running.".to_string())?,
        java_exe: guard
            .java_exe
            .clone()
            .ok_or_else(|| "Java runtime is not initialized yet.".to_string())?,
        jar_path: guard
            .jar_path
            .clone()
            .ok_or_else(|| "Backend JAR is not initialized yet.".to_string())?,
        setup_token: guard.setup_token.clone(),
        shutdown_token: guard.shutdown_token.clone(),
    })
}

fn restart_backend_child(shared: &Arc<Mutex<RuntimeState>>, ctx: &RuntimeContext) -> Result<u16, String> {
    let (backend_child, backend_port) = {
        let guard = shared.lock().expect("runtime state lock poisoned");
        let job_ref = guard
            .job_object
            .as_ref()
            .ok_or_else(|| "Job object missing during backend restart.".to_string())?;
        backend::start_backend(
            &ctx.java_exe,
            &ctx.jar_path,
            &ctx.dirs,
            &ctx.settings,
            ctx.pg_port,
            &ctx.setup_token,
            &ctx.shutdown_token,
            job_ref,
        )?
    };
    let mut guard = shared.lock().expect("runtime state lock poisoned");
    guard.backend_child = Some(backend_child);
    guard.backend_port = Some(backend_port);
    Ok(backend_port)
}

fn restore_archive_with_restart(
    shared: &Arc<Mutex<RuntimeState>>,
    busy_flag: &Arc<AtomicBool>,
    archive_path: &Path,
    display_label: &str,
) -> Result<RestoreResult, String> {
    let _busy = BusyGuard::acquire(busy_flag)?;
    let ctx = snapshot_runtime_context(shared)?;

    backup::validate_backup_archive(archive_path, &ctx.pg_bin_dir, &ctx.dirs.backups)?;

    let safety = backup::create_backup(
        &ctx.pg_bin_dir,
        ctx.pg_port,
        &ctx.dirs,
        &ctx.settings,
        Some("Automatic pre-restore safety snapshot".to_string()),
        "pre-restore",
    )?;

    let (old_child, old_port) = {
        let mut guard = shared.lock().expect("runtime state lock poisoned");
        (guard.backend_child.take(), guard.backend_port.take())
    };
    if let Some(child) = old_child {
        backend::stop_backend(child, old_port, &ctx.shutdown_token);
    }

    let restore_outcome = backup::restore_database_and_uploads(
        archive_path,
        &ctx.pg_bin_dir,
        ctx.pg_port,
        &ctx.dirs,
        &ctx.settings,
    );

    let new_port_result = restart_backend_child(shared, &ctx);

    let restored_uploads_count = match restore_outcome {
        Ok(count) => count,
        Err(err) => {
            if let Err(restart_err) = new_port_result {
                return Err(format!("{err} Additionally, backend restart failed: {restart_err}"));
            }
            return Err(err);
        }
    };

    let new_port = new_port_result?;
    Ok(RestoreResult {
        restored_from: display_label.to_string(),
        safety_backup_file: safety.file_name,
        restored_uploads_count,
        backend_url: format!("http://127.0.0.1:{new_port}"),
    })
}

#[tauri::command]
pub async fn list_backups(state: State<'_, ManagedAppState>) -> Result<BackupListResponse, String> {
    let shared = Arc::clone(&state.runtime);
    tauri::async_runtime::spawn_blocking(move || {
        let backups_dir = {
            let guard = shared.lock().expect("runtime state lock poisoned");
            guard
                .directories
                .as_ref()
                .map(|d| d.backups.clone())
                .ok_or_else(|| "Backups directory is not initialized yet.".to_string())?
        };
        backup::list_backups(&backups_dir)
    })
    .await
    .map_err(|e| format!("Backup list task failed: {e}"))?
}

#[tauri::command]
pub async fn create_backup(
    note: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<BackupEntry, String> {
    let shared = Arc::clone(&state.runtime);
    let busy = Arc::clone(&state.backup_busy);
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = BusyGuard::acquire(&busy)?;
        let ctx = snapshot_runtime_context(&shared)?;
        backup::create_backup(
            &ctx.pg_bin_dir,
            ctx.pg_port,
            &ctx.dirs,
            &ctx.settings,
            note,
            "roopam-backup",
        )
    })
    .await
    .map_err(|e| format!("Backup creation task failed: {e}"))?
}

#[tauri::command]
pub async fn restore_backup(
    file_name: String,
    state: State<'_, ManagedAppState>,
) -> Result<RestoreResult, String> {
    let shared = Arc::clone(&state.runtime);
    let busy = Arc::clone(&state.backup_busy);
    tauri::async_runtime::spawn_blocking(move || {
        let clean_name = backup::sanitize_backup_filename(&file_name)?;
        let backups_dir = {
            let guard = shared.lock().expect("runtime state lock poisoned");
            guard
                .directories
                .as_ref()
                .map(|d| d.backups.clone())
                .ok_or_else(|| "Backups directory is not initialized yet.".to_string())?
        };
        let archive_path = backups_dir.join(&clean_name);
        restore_archive_with_restart(&shared, &busy, &archive_path, &clean_name)
    })
    .await
    .map_err(|e| format!("Restore task failed: {e}"))?
}

#[tauri::command]
pub async fn restore_backup_from_path(
    archive_path: String,
    state: State<'_, ManagedAppState>,
) -> Result<RestoreResult, String> {
    let shared = Arc::clone(&state.runtime);
    let busy = Arc::clone(&state.backup_busy);
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(archive_path.trim());
        let label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("imported-backup.zip")
            .to_string();
        restore_archive_with_restart(&shared, &busy, &path, &label)
    })
    .await
    .map_err(|e| format!("External restore task failed: {e}"))?
}

#[tauri::command]
pub async fn delete_backup(
    file_name: String,
    state: State<'_, ManagedAppState>,
) -> Result<(), String> {
    let shared = Arc::clone(&state.runtime);
    let busy = Arc::clone(&state.backup_busy);
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = BusyGuard::acquire(&busy)?;
        let backups_dir = {
            let guard = shared.lock().expect("runtime state lock poisoned");
            guard
                .directories
                .as_ref()
                .map(|d| d.backups.clone())
                .ok_or_else(|| "Backups directory is not initialized yet.".to_string())?
        };
        backup::delete_backup(&backups_dir, &file_name)
    })
    .await
    .map_err(|e| format!("Delete backup task failed: {e}"))?
}

#[tauri::command]
pub async fn export_backup_file(
    file_name: String,
    destination_path: String,
    state: State<'_, ManagedAppState>,
) -> Result<(), String> {
    let shared = Arc::clone(&state.runtime);
    tauri::async_runtime::spawn_blocking(move || {
        let backups_dir = {
            let guard = shared.lock().expect("runtime state lock poisoned");
            guard
                .directories
                .as_ref()
                .map(|d| d.backups.clone())
                .ok_or_else(|| "Backups directory is not initialized yet.".to_string())?
        };
        backup::export_backup(&backups_dir, &file_name, Path::new(destination_path.trim()))
    })
    .await
    .map_err(|e| format!("Export backup task failed: {e}"))?
}
