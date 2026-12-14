mod capture;
mod constants;
mod eq;
mod note;
mod spectrum;
mod tone;
mod tui;
mod utils;
mod volume;

use anyhow::Result;
use clap::Parser;

/// Espectro ao vivo de todo o som do PC, gerador de tom e equalizador do sistema.
#[derive(Parser)]
#[command(name = "pfrequa", version, about)]
struct Cli {
    /// dB SPL que o fone produz com o sinal no máximo e o volume em 100%; calibra a estimativa de escuta.
    #[arg(long, default_value_t = constants::DEFAULT_SPL_FULL_SCALE)]
    spl_full_scale: f32,
}

fn main() -> Result<()> {
    tui::run(Cli::parse().spl_full_scale)
}
