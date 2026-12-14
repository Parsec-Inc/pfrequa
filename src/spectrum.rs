use std::f32::consts::TAU;
use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::constants::{FFT_SIZE, MAX_HZ, MIN_HZ, SAMPLE_RATE};
use crate::utils::gain_to_db;

/// FFT com janela de Hann que devolve dBFS por bin.
pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_sum: f32,
    buffer: Vec<Complex<f32>>,
}

impl Analyzer {
    pub fn new() -> Self {
        let window: Vec<f32> = (0..FFT_SIZE).map(|i| 0.5 - 0.5 * (TAU * i as f32 / (FFT_SIZE - 1) as f32).cos()).collect();
        Self {
            fft: FftPlanner::new().plan_fft_forward(FFT_SIZE),
            window_sum: window.iter().sum(),
            window,
            buffer: vec![Complex::default(); FFT_SIZE],
        }
    }

    /// Nível em dBFS de cada bin até Nyquist.
    pub fn spectrum(&mut self, samples: &[f32]) -> Vec<f32> {
        for ((slot, sample), weight) in self.buffer.iter_mut().zip(samples).zip(&self.window) {
            *slot = Complex::new(sample * weight, 0.0);
        }
        self.fft.process(&mut self.buffer);
        self.buffer[..=FFT_SIZE / 2].iter().map(|c| gain_to_db(c.norm() * 2.0 / self.window_sum)).collect()
    }
}

/// Largura de um bin, em Hz.
fn bin_hz() -> f32 {
    SAMPLE_RATE as f32 / FFT_SIZE as f32
}

/// Frequência na fração `position` do eixo logarítmico.
fn hz_at(position: f32) -> f32 {
    MIN_HZ * (MAX_HZ / MIN_HZ).powf(position)
}

/// Frequência no centro da coluna `col` de `cols`.
pub fn hz_at_col(col: u16, cols: u16) -> f32 {
    hz_at((col as f32 + 0.5) / cols as f32)
}

/// Coluna de `cols` onde cai a frequência `hz`.
pub fn col_of_hz(hz: f32, cols: u16) -> u16 {
    let position = (hz / MIN_HZ).ln() / (MAX_HZ / MIN_HZ).ln();
    ((position * cols as f32).max(0.0) as u16).min(cols.saturating_sub(1))
}

/// Maior nível em cada uma das `cols` faixas logarítmicas do eixo.
pub fn bands(db: &[f32], cols: u16) -> Vec<f32> {
    let edge = |i: u16| ((hz_at(i as f32 / cols as f32) / bin_hz()).ceil() as usize).min(db.len() - 1);
    (0..cols)
        .map(|col| {
            let start = edge(col);
            db[start..edge(col + 1).max(start + 1)].iter().copied().fold(f32::MIN, f32::max)
        })
        .collect()
}

/// Nível do bin mais próximo de `hz`.
pub fn level_at(db: &[f32], hz: f32) -> f32 {
    db[((hz / bin_hz()).round() as usize).min(db.len() - 1)]
}

/// Frequência mais alta no intervalo mostrado, refinada por interpolação parabólica, e seu nível.
pub fn peak(db: &[f32]) -> (f32, f32) {
    let lo = (MIN_HZ / bin_hz()).ceil() as usize;
    let hi = ((MAX_HZ / bin_hz()) as usize).min(db.len() - 2);
    let k = (lo..=hi).max_by(|&a, &b| db[a].total_cmp(&db[b])).unwrap_or(lo);
    let (a, b, c) = (db[k - 1], db[k], db[k + 1]);
    let curve = a - 2.0 * b + c;
    let shift = if curve != 0.0 { 0.5 * (a - c) / curve } else { 0.0 };
    ((k as f32 + shift) * bin_hz(), b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, amplitude: f32) -> Vec<f32> {
        (0..FFT_SIZE).map(|i| amplitude * (TAU * hz * i as f32 / SAMPLE_RATE as f32).sin()).collect()
    }

    #[test]
    fn finds_peak_of_sine() {
        let db = Analyzer::new().spectrum(&sine(1000.0, 0.5));
        let (hz, level) = peak(&db);
        assert!((hz - 1000.0).abs() < 1.0, "{hz}");
        assert!((level - gain_to_db(0.5)).abs() < 1.5, "{level}");
        assert!((level_at(&db, 1000.0) - level).abs() < 1.5);
    }

    #[test]
    fn maps_columns_and_bands() {
        assert_eq!(col_of_hz(MIN_HZ, 80), 0);
        assert_eq!(col_of_hz(MAX_HZ, 80), 79);
        assert_eq!(col_of_hz(hz_at_col(37, 80), 80), 37);
        let db = Analyzer::new().spectrum(&sine(440.0, 0.3));
        let levels = bands(&db, 80);
        assert_eq!(levels.len(), 80);
        let loudest = (0..80).max_by(|&a, &b| levels[a].total_cmp(&levels[b])).unwrap();
        assert_eq!(loudest as u16, col_of_hz(440.0, 80));
    }
}
