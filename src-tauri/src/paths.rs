use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppDirectories {
    pub root: PathBuf,
    pub postgres: PathBuf,
    pub uploads: PathBuf,
    pub backups: PathBuf,
    pub config: PathBuf,
    pub logs: PathBuf,
}

impl AppDirectories {
    pub fn resolve_and_create(app_local_data_dir: Option<PathBuf>) -> Result<Self, String> {
        let root = if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
            strip_verbatim_prefix(PathBuf::from(local_app_data).join("RoopamBagMall"))
        } else if let Some(dir) = app_local_data_dir {
            strip_verbatim_prefix(dir)
        } else {
            return Err("Could not determine Windows LOCALAPPDATA directory.".to_string());
        };

        let dirs = Self {
            postgres: root.join("postgres"),
            uploads: root.join("uploads"),
            backups: root.join("backups"),
            config: root.join("config"),
            logs: root.join("logs"),
            root,
        };

        for path in [
            &dirs.root,
            &dirs.postgres,
            &dirs.uploads,
            &dirs.backups,
            &dirs.config,
            &dirs.logs,
        ] {
            fs::create_dir_all(path)
                .map_err(|e| format!("Failed to create directory {}: {e}", path.display()))?;
        }

        Ok(dirs)
    }
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{stripped}"))
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

pub fn find_java_executable(resource_dir: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(res) = resource_dir {
        for candidate in [
            res.join("resources").join("jre").join("bin").join("java.exe"),
            res.join("jre").join("bin").join("java.exe"),
        ] {
            if candidate.is_file() {
                return Ok(strip_verbatim_prefix(candidate));
            }
        }
    }

    if cfg!(debug_assertions) {
        let dev_jre = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("jre")
            .join("bin")
            .join("java.exe");
        if dev_jre.is_file() {
            return Ok(strip_verbatim_prefix(dev_jre));
        }

        if let Some(java_home) = env::var_os("JAVA_HOME") {
            let candidate = PathBuf::from(java_home).join("bin").join("java.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }

        let adoptium_root = Path::new(r"C:\Program Files\Eclipse Adoptium");
        if adoptium_root.is_dir() {
            if let Ok(entries) = fs::read_dir(adoptium_root) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("bin").join("java.exe");
                    if candidate.is_file() {
                        return Ok(candidate);
                    }
                }
            }
        }

        return Ok(PathBuf::from("java.exe"));
    }

    Err("Bundled Java runtime (jre/bin/java.exe) was not found.".to_string())
}

fn normalize_windows_path(path: &Path) -> Result<PathBuf, String> {
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("Failed to resolve path {}: {e}", path.display()))?;
    Ok(strip_verbatim_prefix(canonical))
}

pub fn find_backend_jar(resource_dir: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(res) = resource_dir {
        for candidate in [
            res.join("resources").join("backend").join("inventory-management.jar"),
            res.join("backend").join("inventory-management.jar"),
        ] {
            if candidate.is_file() {
                return Ok(strip_verbatim_prefix(candidate));
            }
        }
    }

    // Development fallback relative to CARGO_MANIFEST_DIR or current directory
    if cfg!(debug_assertions) {
        let manifest_jar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("target")
            .join("inventory-management-0.0.1-SNAPSHOT.jar");
        if manifest_jar.is_file() {
            return normalize_windows_path(&manifest_jar);
        }

        for rel in [
            Path::new("../target/inventory-management-0.0.1-SNAPSHOT.jar"),
            Path::new("target/inventory-management-0.0.1-SNAPSHOT.jar"),
        ] {
            if rel.is_file() {
                return normalize_windows_path(rel);
            }
        }
    }

    Err("Backend application JAR (backend/inventory-management.jar) was not found.".to_string())
}

pub fn find_postgres_bin_dir(resource_dir: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(res) = resource_dir {
        for candidate in [
            res.join("resources").join("postgres").join("bin"),
            res.join("postgres").join("bin"),
        ] {
            if candidate.join("postgres.exe").is_file() && candidate.join("initdb.exe").is_file() {
                return Ok(strip_verbatim_prefix(candidate));
            }
        }
    }

    if cfg!(debug_assertions) {
        let dev_pg_bin = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("postgres")
            .join("bin");
        if dev_pg_bin.join("postgres.exe").is_file() && dev_pg_bin.join("initdb.exe").is_file() {
            return Ok(strip_verbatim_prefix(dev_pg_bin));
        }

        let pg_root = Path::new(r"C:\Program Files\PostgreSQL");
        if pg_root.is_dir() {
            if let Ok(entries) = fs::read_dir(pg_root) {
                let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                versions.sort();
                versions.reverse();
                for dir in versions {
                    let bin = dir.join("bin");
                    if bin.join("postgres.exe").is_file() && bin.join("initdb.exe").is_file() {
                        return Ok(bin);
                    }
                }
            }
        }
    }

    Err("Bundled PostgreSQL binaries (postgres/bin/postgres.exe) were not found.".to_string())
}
