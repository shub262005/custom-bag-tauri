use crate::config::AppSettings;
use crate::job_object::JobObject;
use crate::paths::AppDirectories;
use serde::Deserialize;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use crate::job_object::CREATE_NO_WINDOW;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HealthPayload {
    status: String,
    database: String,
}

pub fn start_backend(
    java_exe: &Path,
    jar_path: &Path,
    dirs: &AppDirectories,
    settings: &AppSettings,
    pg_port: u16,
    setup_token: &str,
    shutdown_token: &str,
    job_object: &JobObject,
) -> Result<(Child, u16), String> {
    let backend_log_path = dirs.logs.join("backend.log");
    let console_log_path = dirs.logs.join("backend-console.log");

    let mut cmd = Command::new(java_exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.arg("-Xms128m")
        .arg("-Xmx512m")
        .arg("-jar")
        .arg(jar_path)
        .arg("--spring.profiles.active=desktop")
        .arg("--server.address=127.0.0.1")
        .arg("--server.port=0")
        .env("DB_HOST", "127.0.0.1")
        .env("DB_PORT", pg_port.to_string())
        .env("DB_NAME", &settings.db_name)
        .env("DB_USERNAME", &settings.db_user)
        .env("DB_PASSWORD", &settings.db_password)
        .env("JWT_SECRET", &settings.jwt_secret)
        .env("APP_SETUP_TOKEN", setup_token)
        .env("APP_SHUTDOWN_TOKEN", shutdown_token)
        .env("APP_UPLOAD_DIR", &dirs.uploads)
        .env("LAN_PHONE_SCANNER_ENABLED", "false")
        .env("LOGGING_FILE_NAME", &backend_log_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch Java backend ({}): {e}", java_exe.display()))?;

    if let Err(err) = job_object.assign(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }

    let (port_tx, port_rx) = mpsc::channel::<u16>();

    if let Some(stdout) = child.stdout.take() {
        let log_copy = console_log_path.clone();
        let tx = port_tx.clone();
        thread::spawn(move || {
            let mut file = OpenOptions::new().create(true).append(true).open(log_copy).ok();
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(ref mut f) = file {
                    let _ = writeln!(f, "{line}");
                }
                if let Some(port) = extract_backend_port(&line) {
                    let _ = tx.send(port);
                }
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let log_copy = console_log_path.clone();
        thread::spawn(move || {
            let mut file = OpenOptions::new().create(true).append(true).open(log_copy).ok();
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(ref mut f) = file {
                    let _ = writeln!(f, "[ERR] {line}");
                }
                if let Some(port) = extract_backend_port(&line) {
                    let _ = port_tx.send(port);
                }
            }
        });
    }

    let port_deadline = Instant::now() + Duration::from_secs(45);
    let bound_port = loop {
        if let Ok(port) = port_rx.recv_timeout(Duration::from_millis(200)) {
            break port;
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "Java backend exited unexpectedly during startup (status: {status}). Check {}",
                backend_log_path.display()
            ));
        }
        if Instant::now() >= port_deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Timed out waiting for Spring Boot to bind a local port. Check {}",
                backend_log_path.display()
            ));
        }
    };

    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP health client: {e}"))?;

    let health_url = format!("http://127.0.0.1:{bound_port}/api/v1/health");
    let health_deadline = Instant::now() + Duration::from_secs(30);

    while Instant::now() < health_deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "Java backend stopped before passing health check (status: {status}). Check {}",
                backend_log_path.display()
            ));
        }

        if let Ok(resp) = client.get(&health_url).send() {
            if resp.status().is_success() {
                if let Ok(payload) = resp.json::<HealthPayload>() {
                    if payload.status == "UP" && payload.database == "UP" {
                        return Ok((child, bound_port));
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(200));
    }

    stop_backend(child, Some(bound_port), shutdown_token);
    Err(format!(
        "Backend health check did not become ready at {health_url}. Check {}",
        backend_log_path.display()
    ))
}

pub fn stop_backend(mut child: Child, port: Option<u16>, shutdown_token: &str) {
    if let Some(p) = port {
        if let Ok(client) = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
        {
            let url = format!("http://127.0.0.1:{p}/api/v1/internal/shutdown");
            let _ = client
                .post(url)
                .header("X-Internal-Token", shutdown_token)
                .send();
        }
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }

    let _ = child.kill();
    let _ = child.wait();
}

fn extract_backend_port(line: &str) -> Option<u16> {
    if let Some(pos) = line.find("ROOPAM_BACKEND_PORT=") {
        let rest = &line[pos + "ROOPAM_BACKEND_PORT=".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(port) = digits.parse::<u16>() {
            if port > 0 {
                return Some(port);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::extract_backend_port;

    #[test]
    fn parses_port_from_backend_log_line() {
        assert_eq!(
            extract_backend_port("2026-12-02 INFO PortStartupLogger : ROOPAM_BACKEND_PORT=54321"),
            Some(54321)
        );
        assert_eq!(extract_backend_port("ROOPAM_BACKEND_PORT=0"), None);
        assert_eq!(extract_backend_port("unrelated log line"), None);
    }
}
