use crate::config::{save_settings, AppSettings};
use crate::job_object::JobObject;
use std::fs::{self, OpenOptions};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use crate::job_object::CREATE_NO_WINDOW;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub(crate) fn hidden_command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn ensure_cluster_initialized(
    pg_bin_dir: &Path,
    pgdata_dir: &Path,
    config_dir: &Path,
    logs_dir: &Path,
    settings: &AppSettings,
) -> Result<(), String> {
    if pgdata_dir.join("PG_VERSION").is_file() {
        return Ok(());
    }

    fs::create_dir_all(pgdata_dir)
        .map_err(|e| format!("Failed to create PostgreSQL data directory: {e}"))?;

    let pw_file = config_dir.join(".pgpass.tmp");
    fs::write(&pw_file, &settings.db_password)
        .map_err(|e| format!("Failed to write temporary database password file: {e}"))?;

    let initdb = pg_bin_dir.join("initdb.exe");
    let output = hidden_command(&initdb)
        .arg("-D")
        .arg(pgdata_dir)
        .arg("-U")
        .arg(&settings.db_user)
        .arg("--auth=scram-sha-256")
        .arg(format!("--pwfile={}", pw_file.display()))
        .arg("-E")
        .arg("UTF8")
        .arg("--locale=C")
        .output();

    let _ = fs::remove_file(&pw_file);

    let output = output.map_err(|e| format!("Failed to run initdb.exe: {e}"))?;
    let log_text = format!(
        "=== initdb stdout ===\n{}\n=== initdb stderr ===\n{}\n",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::write(logs_dir.join("postgres-init.log"), &log_text);

    if !output.status.success() {
        return Err(format!(
            "Database initialization (initdb) failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Ok(())
}

fn stop_existing_cluster_if_running(pg_bin_dir: &Path, pgdata_dir: &Path) {
    if !pgdata_dir.join("PG_VERSION").is_file() {
        return;
    }
    let pg_ctl = pg_bin_dir.join("pg_ctl.exe");
    if let Ok(status) = hidden_command(&pg_ctl)
        .arg("status")
        .arg("-D")
        .arg(pgdata_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        if status.success() {
            let _ = hidden_command(&pg_ctl)
                .arg("stop")
                .arg("-D")
                .arg(pgdata_dir)
                .arg("-m")
                .arg("fast")
                .arg("-t")
                .arg("10")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

pub fn start_postgres(
    pg_bin_dir: &Path,
    pgdata_dir: &Path,
    config_dir: &Path,
    logs_dir: &Path,
    settings: &mut AppSettings,
    job_object: &JobObject,
) -> Result<(Child, u16), String> {
    stop_existing_cluster_if_running(pg_bin_dir, pgdata_dir);

    let postgres_exe = pg_bin_dir.join("postgres.exe");
    let pg_isready_exe = pg_bin_dir.join("pg_isready.exe");
    let log_path = logs_dir.join("postgres.log");

    let mut candidate_ports = Vec::with_capacity(32);
    candidate_ports.push(settings.preferred_pg_port);
    for port in 54330..=54360 {
        if port != settings.preferred_pg_port {
            candidate_ports.push(port);
        }
    }

    let mut last_error = String::new();

    for port in candidate_ports {
        let stdout_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("Failed to open {}: {e}", log_path.display()))?;
        let stderr_file = stdout_file
            .try_clone()
            .map_err(|e| format!("Failed to clone PostgreSQL log handle: {e}"))?;

        let mut child = hidden_command(&postgres_exe)
            .arg("-D")
            .arg(pgdata_dir)
            .arg("-h")
            .arg("127.0.0.1")
            .arg("-p")
            .arg(port.to_string())
            .stdout(Stdio::from(stdout_file))
            .stderr(Stdio::from(stderr_file))
            .spawn()
            .map_err(|e| format!("Failed to start postgres.exe: {e}"))?;

        if let Err(err) = job_object.assign(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(err);
        }

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut ready = false;
        let mut exited_early = false;

        while Instant::now() < deadline {
            if let Ok(Some(status)) = child.try_wait() {
                exited_early = true;
                last_error = format!("postgres.exe exited on port {port} with status {status}");
                break;
            }

            if let Ok(status) = hidden_command(&pg_isready_exe)
                .arg("-h")
                .arg("127.0.0.1")
                .arg("-p")
                .arg(port.to_string())
                .arg("-U")
                .arg(&settings.db_user)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
            {
                if status.success() {
                    ready = true;
                    break;
                }
            }

            thread::sleep(Duration::from_millis(150));
        }

        if ready {
            if settings.preferred_pg_port != port {
                settings.preferred_pg_port = port;
                let _ = save_settings(config_dir, settings);
            }
            return Ok((child, port));
        }

        if !exited_early {
            let _ = stop_postgres_by_ctl(pg_bin_dir, pgdata_dir);
            let _ = child.kill();
            let _ = child.wait();
            last_error = format!("Timed out waiting for PostgreSQL readiness on port {port}.");
        }
    }

    let tail = read_log_tail(&log_path, 1500);
    Err(format!(
        "Could not start local PostgreSQL database ({last_error}).\n{tail}"
    ))
}

pub fn ensure_database_exists(
    pg_bin_dir: &Path,
    port: u16,
    settings: &AppSettings,
) -> Result<(), String> {
    let psql_exe = pg_bin_dir.join("psql.exe");
    let check_sql = format!(
        "SELECT 1 FROM pg_database WHERE datname = '{}';",
        settings.db_name.replace('\'', "''")
    );

    let check = hidden_command(&psql_exe)
        .env("PGPASSWORD", &settings.db_password)
        .arg("-h")
        .arg("127.0.0.1")
        .arg("-p")
        .arg(port.to_string())
        .arg("-U")
        .arg(&settings.db_user)
        .arg("-d")
        .arg("postgres")
        .arg("-tAc")
        .arg(&check_sql)
        .output()
        .map_err(|e| format!("Failed to run psql.exe: {e}"))?;

    if !check.status.success() {
        return Err(format!(
            "Failed to query PostgreSQL databases: {}",
            String::from_utf8_lossy(&check.stderr).trim()
        ));
    }

    if String::from_utf8_lossy(&check.stdout).trim() == "1" {
        return Ok(());
    }

    let create_sql = format!(
        "CREATE DATABASE \"{}\";",
        settings.db_name.replace('"', "\"\"")
    );
    let create = hidden_command(&psql_exe)
        .env("PGPASSWORD", &settings.db_password)
        .arg("-h")
        .arg("127.0.0.1")
        .arg("-p")
        .arg(port.to_string())
        .arg("-U")
        .arg(&settings.db_user)
        .arg("-d")
        .arg("postgres")
        .arg("-v")
        .arg("ON_ERROR_STOP=1")
        .arg("-c")
        .arg(&create_sql)
        .output()
        .map_err(|e| format!("Failed to create database via psql.exe: {e}"))?;

    if !create.status.success() {
        return Err(format!(
            "Failed to create database {}: {}",
            settings.db_name,
            String::from_utf8_lossy(&create.stderr).trim()
        ));
    }

    Ok(())
}

pub fn stop_postgres(pg_bin_dir: &Path, pgdata_dir: &Path, mut child: Child) {
    let _ = stop_postgres_by_ctl(pg_bin_dir, pgdata_dir);

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }

    let _ = child.kill();
    let _ = child.wait();
}

fn stop_postgres_by_ctl(pg_bin_dir: &Path, pgdata_dir: &Path) -> Result<(), String> {
    let pg_ctl = pg_bin_dir.join("pg_ctl.exe");
    let status = hidden_command(&pg_ctl)
        .arg("stop")
        .arg("-D")
        .arg(pgdata_dir)
        .arg("-m")
        .arg("fast")
        .arg("-t")
        .arg("15")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Failed to execute pg_ctl stop: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("pg_ctl stop exited with {status}"))
    }
}

fn read_log_tail(path: &Path, max_chars: usize) -> String {
    match fs::read_to_string(path) {
        Ok(content) if content.len() > max_chars => content[content.len() - max_chars..].to_string(),
        Ok(content) => content,
        Err(_) => String::new(),
    }
}
