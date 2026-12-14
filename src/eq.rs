use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use anyhow::{Context, Result, bail};

use crate::constants::{APP_NAME, EQ_BANDS, EQ_CONF, EQ_GAINS_FILE, EQ_MAX_DB, EQ_NODE, EQ_Q, EQ_SERVICE};
use crate::utils::{config_dir, quiet_command, write_atomic};

/// Arquivo do filter-chain; existir é o que liga o equalizador.
fn conf_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("pipewire/filter-chain.conf.d").join(EQ_CONF))
}

/// Arquivo com os ganhos salvos, um por linha.
fn gains_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(APP_NAME).join(EQ_GAINS_FILE))
}

/// Configuração do filter-chain com as bandas em série.
fn render(gains: &[f32]) -> String {
    let mut nodes = String::new();
    let mut links = String::new();
    for (i, (hz, gain)) in EQ_BANDS.iter().zip(gains).enumerate() {
        let n = i + 1;
        let _ = writeln!(
            nodes,
            "          {{ type = builtin name = eq_band_{n} label = bq_peaking control = {{ \"Freq\" = {hz:.1} \"Q\" = {EQ_Q} \"Gain\" = {gain:.1} }} }}"
        );
        if n > 1 {
            let _ = writeln!(links, "          {{ output = \"eq_band_{}:Out\" input = \"eq_band_{n}:In\" }}", n - 1);
        }
    }
    // filter.smart faz o WirePlumber pôr o filtro na frente da saída padrão, qualquer que seja.
    format!(
        "# Gerado pelo pfrequa; os ganhos mudam pela interface.
context.modules = [
  {{ name = libpipewire-module-filter-chain
    args = {{
      node.description = \"Equalizador pfrequa\"
      media.name = \"Equalizador pfrequa\"
      filter.graph = {{
        nodes = [
{nodes}        ]
        links = [
{links}        ]
      }}
      audio.channels = 2
      audio.position = [ FL FR ]
      capture.props = {{
        node.name = \"{EQ_NODE}\"
        media.class = Audio/Sink
        filter.smart = true
        filter.smart.name = \"{EQ_NODE}\"
      }}
      playback.props = {{
        node.name = \"{EQ_NODE}.output\"
        node.passive = true
      }}
    }}
  }}
]
"
    )
}

/// Ganhos de `text`, um por linha; `None` se não houver um por banda.
fn parse_gains(text: &str) -> Option<Vec<f32>> {
    let gains: Vec<f32> = text.lines().map(|line| line.trim().parse::<f32>().ok()).collect::<Option<_>>()?;
    (gains.len() == EQ_BANDS.len()).then(|| gains.into_iter().map(|gain| gain.clamp(-EQ_MAX_DB, EQ_MAX_DB)).collect())
}

/// Ganhos salvos, ou tudo em 0 dB.
pub fn load_gains() -> Vec<f32> {
    gains_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| parse_gains(&text))
        .unwrap_or_else(|| vec![0.0; EQ_BANDS.len()])
}

/// Se o equalizador está ligado.
pub fn is_enabled() -> bool {
    conf_path().is_some_and(|path| path.exists())
}

/// Parâmetros do `pw-cli set-param` para todos os ganhos.
fn props(gains: &[f32]) -> String {
    let params: Vec<String> = gains.iter().enumerate().map(|(i, gain)| format!("\"eq_band_{}:Gain\" {gain:.1}", i + 1)).collect();
    format!("{{ params = [ {} ] }}", params.join(" "))
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let status = quiet_command(program, args).status().with_context(|| format!("não consegui rodar o {program}"))?;
    if !status.success() {
        bail!("{program} {} falhou", args.join(" "));
    }
    Ok(())
}

/// Pedido para a thread do equalizador.
enum Request {
    Gains(Vec<f32>),
    Enabled(bool),
}

/// Grava os ganhos; com o equalizador ligado, atualiza a configuração e aplica ao vivo.
fn apply_gains(gains: &[f32]) -> Result<()> {
    let path = gains_path().context("sem $HOME para salvar o equalizador")?;
    let text: String = gains.iter().map(|gain| format!("{gain:.1}\n")).collect();
    write_atomic(&path, &text).with_context(|| format!("não consegui gravar {}", path.display()))?;
    // O disco decide se está ligado: outra janela do pfrequa pode ter ligado ou desligado.
    if !is_enabled() {
        return Ok(());
    }
    let conf = conf_path().context("sem $HOME para salvar o equalizador")?;
    write_atomic(&conf, &render(gains)).with_context(|| format!("não consegui gravar {}", conf.display()))?;
    run("pw-cli", &["set-param", EQ_NODE, "Props", &props(gains)]).context("não consegui aplicar o ganho")
}

/// Cria ou apaga a configuração e reinicia o serviço para valer.
fn apply_enabled(on: bool, gains: &[f32]) -> Result<()> {
    let conf = conf_path().context("sem $HOME para salvar o equalizador")?;
    if on {
        write_atomic(&conf, &render(gains)).with_context(|| format!("não consegui gravar {}", conf.display()))?;
        run("systemctl", &["--user", "enable", EQ_SERVICE])?;
    } else if conf.exists() {
        std::fs::remove_file(&conf).with_context(|| format!("não consegui apagar {}", conf.display()))?;
    }
    run("systemctl", &["--user", "restart", EQ_SERVICE])
}

/// Thread que grava e aplica o equalizador, sempre com o pedido mais recente.
pub struct Equalizer {
    sender: Sender<Request>,
    pub errors: Receiver<String>,
}

impl Equalizer {
    pub fn spawn(gains: Vec<f32>) -> Self {
        let (sender, requests) = mpsc::channel();
        let (error_sender, errors) = mpsc::channel();
        std::thread::spawn(move || {
            let mut gains = gains;
            while let Ok(first) = requests.recv() {
                let (mut new_gains, mut enabled) = (None, None);
                for request in std::iter::once(first).chain(requests.try_iter()) {
                    match request {
                        Request::Gains(requested) => new_gains = Some(requested),
                        Request::Enabled(on) => enabled = Some(on),
                    }
                }
                let changed_gains = new_gains.is_some();
                gains = new_gains.unwrap_or(gains);
                let result = match enabled {
                    // A configuração nova já leva os ganhos; só falta salvá-los.
                    Some(on) => apply_enabled(on, &gains).and_then(|()| if changed_gains { apply_gains(&gains) } else { Ok(()) }),
                    None => apply_gains(&gains),
                };
                if let Err(error) = result {
                    let _ = error_sender.send(format!("{error:#}"));
                }
            }
        });
        Self { sender, errors }
    }

    pub fn set_gains(&self, gains: &[f32]) {
        let _ = self.sender.send(Request::Gains(gains.to_vec()));
    }

    pub fn set_enabled(&self, on: bool) {
        let _ = self.sender.send(Request::Enabled(on));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_conf() {
        let conf = render(&[1.5; EQ_BANDS.len()]);
        assert!(conf.contains("eq_band_10") && conf.contains("input = \"eq_band_10:In\"") && conf.contains("filter.smart = true"));
        assert!(conf.contains("\"Gain\" = 1.5"));
        assert_eq!(conf.matches('{').count(), conf.matches('}').count());
    }

    #[test]
    fn parses_gains() {
        let text: String = (0..EQ_BANDS.len()).map(|i| format!("{}\n", i as f32 - 4.0)).collect();
        assert_eq!(parse_gains(&text), Some((0..EQ_BANDS.len()).map(|i| i as f32 - 4.0).collect()));
        assert_eq!(parse_gains("3.0\n"), None);
        assert_eq!(parse_gains(&"x\n".repeat(EQ_BANDS.len())), None);
        assert_eq!(parse_gains(&"30\n".repeat(EQ_BANDS.len())), Some(vec![EQ_MAX_DB; EQ_BANDS.len()]));
    }

    #[test]
    fn builds_props() {
        assert_eq!(props(&[1.0, -2.5]), "{ params = [ \"eq_band_1:Gain\" 1.0 \"eq_band_2:Gain\" -2.5 ] }");
    }
}
