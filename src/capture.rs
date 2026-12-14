use std::io::Read;
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver};

use anyhow::{Context, Result};

use crate::constants::{FFT_SIZE, HOP, SAMPLE_BYTES};
use crate::spectrum::Analyzer;
use crate::utils::pulse_command;

/// Começa a capturar o que a saída padrão toca; cada espectro novo (dBFS por bin) chega pelo canal.
pub fn start() -> Result<Receiver<Vec<f32>>> {
    // @DEFAULT_MONITOR@ acompanha a saída padrão, Bluetooth incluído; com o equalizador ligado, o WirePlumber pega a entrada dele.
    let mut child = pulse_command("parec")
        .args(["-d", "@DEFAULT_MONITOR@"])
        .stdout(Stdio::piped())
        .spawn()
        .context("não consegui abrir o parec (pacote pulseaudio-utils)")?;
    let mut stdout = child.stdout.take().context("o parec não abriu a saída")?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut analyzer = Analyzer::new();
        let mut window = vec![0.0f32; FFT_SIZE];
        let mut bytes = [0u8; HOP * SAMPLE_BYTES];
        while stdout.read_exact(&mut bytes).is_ok() {
            window.copy_within(HOP.., 0);
            for (slot, raw) in window[FFT_SIZE - HOP..].iter_mut().zip(bytes.chunks_exact(SAMPLE_BYTES)) {
                *slot = f32::from_le_bytes(raw.try_into().expect("chunks_exact dá pedaços do tamanho da amostra"));
            }
            if sender.send(analyzer.spectrum(&window)).is_err() {
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
    Ok(receiver)
}
