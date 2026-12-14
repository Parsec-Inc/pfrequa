use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::constants::{LATENCY_MS, MIN_AMPLITUDE, SAMPLE_RATE};

/// `parec` ou `pacat` no formato de áudio do app.
pub fn pulse_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args(["--raw", "--format=float32le", "--channels=1"])
        .arg(format!("--rate={SAMPLE_RATE}"))
        .arg(format!("--latency-msec={LATENCY_MS}"))
        .stderr(Stdio::null());
    command
}

/// Comando sem entrada nem saída.
pub fn quiet_command(program: &str, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// Decibéis em amplitude.
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Amplitude em decibéis.
pub fn gain_to_db(gain: f32) -> f32 {
    20.0 * (gain + MIN_AMPLITUDE).log10()
}

/// Diretório de configuração do usuário.
pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

/// Grava `contents` num temporário ao lado e renomeia.
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("tmp");
    std::fs::File::create(&temp)?.write_all(contents.as_bytes())?;
    std::fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_db() {
        assert!((gain_to_db(db_to_gain(-24.0)) + 24.0).abs() < 1e-4);
        assert!((db_to_gain(-6.0206) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn writes_atomically() {
        let dir = std::env::temp_dir().join(format!("pfrequa-test-{}", std::process::id()));
        let path = dir.join("sub/file.conf");
        write_atomic(&path, "a").unwrap();
        write_atomic(&path, "b").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b");
        assert!(!path.with_extension("tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
