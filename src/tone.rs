use std::f32::consts::TAU;
use std::io::Write;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::constants::{SAMPLE_BYTES, SAMPLE_RATE, TONE_CHUNK, TONE_LEAD, TONE_RAMP, TONE_SILENT};
use crate::utils::{db_to_gain, pulse_command};

/// Frequência, ganho e se continua tocando, lidos pela thread do tom.
struct Shared {
    hz: AtomicU32,
    gain: AtomicU32,
    playing: AtomicBool,
}

/// Senoide tocando na saída padrão; ao ser descartada, some com fade.
pub struct Tone {
    shared: Arc<Shared>,
}

impl Tone {
    /// Começa a tocar `hz` com volume `db`.
    pub fn start(hz: f32, db: f32) -> Result<Self> {
        let mut child =
            pulse_command("pacat").arg("--playback").stdin(Stdio::piped()).spawn().context("não consegui abrir o pacat")?;
        let mut stdin = child.stdin.take().context("o pacat não abriu a entrada")?;
        let shared = Arc::new(Shared {
            hz: AtomicU32::new(hz.to_bits()),
            gain: AtomicU32::new(db_to_gain(db).to_bits()),
            playing: AtomicBool::new(true),
        });
        let state = shared.clone();
        std::thread::spawn(move || {
            let mut oscillator = Oscillator::default();
            let mut chunk = [0.0f32; TONE_CHUNK];
            let mut bytes = Vec::with_capacity(TONE_CHUNK * SAMPLE_BYTES);
            let started = Instant::now();
            let mut written = 0usize;
            loop {
                // Escrever no ritmo do relógio evita fila no pipe; trocas de frequência e volume chegam logo.
                let ahead = Duration::from_secs_f64(written as f64 / SAMPLE_RATE as f64).saturating_sub(started.elapsed());
                std::thread::sleep(ahead.saturating_sub(TONE_LEAD));
                let stopping = !state.playing.load(Ordering::Relaxed);
                let target = if stopping { 0.0 } else { f32::from_bits(state.gain.load(Ordering::Relaxed)) };
                oscillator.fill(&mut chunk, f32::from_bits(state.hz.load(Ordering::Relaxed)), target);
                bytes.clear();
                bytes.extend(chunk.iter().flat_map(|sample| sample.to_le_bytes()));
                written += TONE_CHUNK;
                if stdin.write_all(&bytes).is_err() || (stopping && oscillator.gain < TONE_SILENT) {
                    break;
                }
            }
            // Fechar a entrada deixa o pacat tocar o fim do fade antes de sair.
            drop(stdin);
            let _ = child.wait();
        });
        Ok(Self { shared })
    }

    pub fn set_hz(&self, hz: f32) {
        self.shared.hz.store(hz.to_bits(), Ordering::Relaxed);
    }

    pub fn set_db(&self, db: f32) {
        self.shared.gain.store(db_to_gain(db).to_bits(), Ordering::Relaxed);
    }
}

impl Drop for Tone {
    fn drop(&mut self) {
        self.shared.playing.store(false, Ordering::Relaxed);
    }
}

/// Senoide de fase contínua cujo ganho desliza até o alvo.
#[derive(Default)]
struct Oscillator {
    phase: f32,
    gain: f32,
}

impl Oscillator {
    fn fill(&mut self, chunk: &mut [f32], hz: f32, target: f32) {
        let step = TAU * hz / SAMPLE_RATE as f32;
        for sample in chunk {
            self.gain += (target - self.gain) * TONE_RAMP;
            *sample = self.gain * self.phase.sin();
            self.phase = (self.phase + step) % TAU;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::FFT_SIZE;
    use crate::spectrum::{Analyzer, peak};

    #[test]
    fn oscillator_plays_requested_frequency_and_level() {
        let mut oscillator = Oscillator { phase: 0.0, gain: db_to_gain(-20.0) };
        let mut samples = vec![0.0; FFT_SIZE];
        oscillator.fill(&mut samples, 1234.0, db_to_gain(-20.0));
        let (hz, level) = peak(&Analyzer::new().spectrum(&samples));
        assert!((hz - 1234.0).abs() < 1.0, "{hz}");
        assert!((level + 20.0).abs() < 1.5, "{level}");
    }

    #[test]
    fn oscillator_fades_out() {
        let mut oscillator = Oscillator { phase: 0.0, gain: 1.0 };
        let mut samples = vec![0.0; SAMPLE_RATE as usize / 10];
        oscillator.fill(&mut samples, 440.0, 0.0);
        assert!(oscillator.gain < TONE_SILENT);
        assert!(samples.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.1));
    }
}
