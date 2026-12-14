use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};

use crate::constants::{VOLUME_CURVE_EXPONENT, VOLUME_POLL};

/// Volume da saída padrão em dB, lido de tempos em tempos; mudo chega como infinito negativo.
pub fn watch() -> Receiver<f32> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        loop {
            let output = Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).stderr(Stdio::null()).output();
            if let Some(db) = output.ok().and_then(|output| parse(&String::from_utf8_lossy(&output.stdout)))
                && sender.send(db).is_err()
            {
                return;
            }
            std::thread::sleep(VOLUME_POLL);
        }
    });
    receiver
}

/// Volume em dB a partir da saída do `wpctl get-volume`.
fn parse(text: &str) -> Option<f32> {
    if text.contains("[MUTED]") {
        return Some(f32::NEG_INFINITY);
    }
    let volume: f32 = text.strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok()?;
    // O wpctl mostra o volume na escala cúbica dos controles de volume.
    Some(20.0 * VOLUME_CURVE_EXPONENT * volume.log10())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl() {
        assert_eq!(parse("Volume: 1.00\n"), Some(0.0));
        assert!((parse("Volume: 0.50\n").unwrap() + 18.06).abs() < 0.01);
        assert_eq!(parse("Volume: 0.30 [MUTED]\n"), Some(f32::NEG_INFINITY));
        assert_eq!(parse("Volume: 0.00\n"), Some(f32::NEG_INFINITY));
        assert_eq!(parse("erro"), None);
    }
}
