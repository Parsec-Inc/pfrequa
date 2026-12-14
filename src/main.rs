mod capture;
mod constants;
mod eq;
mod note;
mod spectrum;
mod tone;
mod tui;
mod utils;

use anyhow::Result;
use clap::Parser;

/// Espectro ao vivo de todo o som do PC, gerador de tom e equalizador do sistema.
#[derive(Parser)]
#[command(name = "pfrequa", version, about)]
struct Cli {}

fn main() -> Result<()> {
    Cli::parse();
    tui::run()
}
