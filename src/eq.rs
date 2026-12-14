use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use anyhow::{Context, Result, bail};

use crate::constants::{
    APP_NAME, EQ_BANDS, EQ_CONF, EQ_GAINS_FILE, EQ_LEGACY_BANDS, EQ_MAX_BANDS, EQ_MAX_DB, EQ_MAX_Q, EQ_MIN_Q, EQ_NODE, EQ_Q,
    EQ_SAME_BAND_HZ, EQ_SERVICE, MAX_HZ, MIN_HZ,
};
use crate::utils::{config_dir, quiet_command, write_atomic};

/// Arquivo do filter-chain; existir é o que liga o equalizador.
fn conf_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("pipewire/filter-chain.conf.d").join(EQ_CONF))
}

/// Arquivo com as bandas salvas.
fn gains_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(APP_NAME).join(EQ_GAINS_FILE))
}

/// Uma banda do equalizador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub hz: f32,
    pub q: f32,
    pub gain: f32,
}

impl Band {
    fn new(hz: f32) -> Self {
        Self { hz, q: EQ_Q, gain: 0.0 }
    }

    /// Se é uma das bandas fixas, que não podem ser apagadas.
    pub fn is_fixed(&self) -> bool {
        EQ_BANDS.iter().any(|&hz| same_hz(hz, self.hz))
    }

    /// Largura da banda em oitavas.
    pub fn octaves(&self) -> f32 {
        2.0 / std::f32::consts::LN_2 * (1.0 / (2.0 * self.q)).asinh()
    }
}

/// Se duas frequências são a mesma banda.
fn same_hz(a: f32, b: f32) -> bool {
    (a - b).abs() < EQ_SAME_BAND_HZ
}

/// Bandas fixas, todas em 0 dB.
fn default_bands() -> Vec<Band> {
    EQ_BANDS.iter().map(|&hz| Band::new(hz)).collect()
}

/// Limita os valores, garante as bandas fixas e ordena por frequência.
fn normalize(mut bands: Vec<Band>) -> Vec<Band> {
    for band in &mut bands {
        band.hz = band.hz.clamp(MIN_HZ, MAX_HZ);
        band.q = band.q.clamp(EQ_MIN_Q, EQ_MAX_Q);
        band.gain = band.gain.clamp(-EQ_MAX_DB, EQ_MAX_DB);
    }
    for hz in EQ_BANDS {
        if !bands.iter().any(|band| same_hz(band.hz, hz)) {
            bands.push(Band::new(hz));
        }
    }
    bands.sort_by(|a, b| a.hz.total_cmp(&b.hz));
    bands.dedup_by(|a, b| same_hz(a.hz, b.hz));
    bands
}

/// Bandas de `text`: "Hz Q ganho" por linha, ou o formato antigo com só o ganho.
fn parse_bands(text: &str) -> Option<Vec<Band>> {
    let rows: Vec<Vec<f32>> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split_whitespace().map(|field| field.parse().ok()).collect::<Option<_>>())
        .collect::<Option<_>>()?;
    let bands = if rows.iter().all(|row| row.len() == 3) {
        rows.iter().map(|row| Band { hz: row[0], q: row[1], gain: row[2] }).collect()
    } else if rows.len() == EQ_LEGACY_BANDS && rows.iter().all(|row| row.len() == 1) {
        EQ_BANDS.iter().zip(&rows).map(|(&hz, row)| Band { gain: row[0], ..Band::new(hz) }).collect()
    } else {
        return None;
    };
    Some(normalize(bands))
}

/// Bandas salvas, ou as fixas em 0 dB.
pub fn load_bands() -> Vec<Band> {
    gains_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| parse_bands(&text))
        .unwrap_or_else(default_bands)
}

/// Posição da banda em `hz`, criando-a se não existir e houver espaço.
pub fn add_band(bands: &mut Vec<Band>, hz: f32) -> Option<usize> {
    if let Some(index) = bands.iter().position(|band| same_hz(band.hz, hz)) {
        return Some(index);
    }
    if bands.len() >= EQ_MAX_BANDS {
        return None;
    }
    let index = bands.partition_point(|band| band.hz < hz);
    bands.insert(index, Band::new(hz));
    Some(index)
}

/// Configuração do filter-chain com as bandas em série.
fn render(bands: &[Band]) -> String {
    let mut nodes = String::new();
    let mut links = String::new();
    for (i, band) in bands.iter().enumerate() {
        let n = i + 1;
        let _ = writeln!(
            nodes,
            "          {{ type = builtin name = eq_band_{n} label = bq_peaking control = {{ \"Freq\" = {:.1} \"Q\" = {:.3} \"Gain\" = {:.1} }} }}",
            band.hz, band.q, band.gain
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

/// Se o equalizador está ligado.
pub fn is_enabled() -> bool {
    conf_path().is_some_and(|path| path.exists())
}

/// Parâmetros do `pw-cli set-param` com ganho e Q de todas as bandas.
fn props(bands: &[Band]) -> String {
    let params: Vec<String> = bands
        .iter()
        .enumerate()
        .map(|(i, band)| format!("\"eq_band_{n}:Gain\" {:.1} \"eq_band_{n}:Q\" {:.3}", band.gain, band.q, n = i + 1))
        .collect();
    format!("{{ params = [ {} ] }}", params.join(" "))
}

/// Frequências gravadas numa configuração, que definem o grafo do filtro.
fn conf_layout(conf: &str) -> Vec<String> {
    conf.lines().filter_map(|line| Some(line.split("\"Freq\" = ").nth(1)?.split_whitespace().next()?.to_string())).collect()
}

/// Grava `text` em `path`, com o erro dizendo qual arquivo falhou.
fn save(path: Option<PathBuf>, text: &str) -> Result<()> {
    let path = path.context("sem $HOME para salvar o equalizador")?;
    write_atomic(&path, text).with_context(|| format!("não consegui gravar {}", path.display()))
}

/// Grava o arquivo das bandas.
fn save_bands(bands: &[Band]) -> Result<()> {
    save(gains_path(), &bands.iter().map(|band| format!("{:.1} {:.3} {:.1}\n", band.hz, band.q, band.gain)).collect::<String>())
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
    Bands(Vec<Band>),
    Enabled(bool),
}

/// Reinicia o serviço para a configuração gravada valer.
fn restart() -> Result<()> {
    run("systemctl", &["--user", "enable", EQ_SERVICE])?;
    run("systemctl", &["--user", "restart", EQ_SERVICE])
}

/// Grava as bandas; com o equalizador ligado, aplica ao vivo ou reinicia se o grafo mudou.
fn apply_bands(bands: &[Band]) -> Result<()> {
    save_bands(bands)?;
    // O disco decide se está ligado: outra janela do pfrequa pode ter ligado ou desligado.
    if !is_enabled() {
        return Ok(());
    }
    let conf = render(bands);
    let loaded = conf_path().and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    let graph_changed = conf_layout(&loaded) != conf_layout(&conf);
    save(conf_path(), &conf)?;
    if graph_changed {
        restart()
    } else {
        run("pw-cli", &["set-param", EQ_NODE, "Props", &props(bands)]).context("não consegui aplicar o equalizador")
    }
}

/// Liga gravando a configuração, ou desliga apagando-a; nos dois casos reinicia o serviço.
fn apply_enabled(on: bool, bands: &[Band]) -> Result<()> {
    if on {
        save(conf_path(), &render(bands))?;
        return restart();
    }
    let conf = conf_path().context("sem $HOME para salvar o equalizador")?;
    if conf.exists() {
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
    pub fn spawn(bands: Vec<Band>) -> Self {
        let (sender, requests) = mpsc::channel();
        let (error_sender, errors) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bands = bands;
            while let Ok(first) = requests.recv() {
                let (mut new_bands, mut enabled) = (None, None);
                for request in std::iter::once(first).chain(requests.try_iter()) {
                    match request {
                        Request::Bands(requested) => new_bands = Some(requested),
                        Request::Enabled(on) => enabled = Some(on),
                    }
                }
                let changed = new_bands.is_some();
                bands = new_bands.unwrap_or(bands);
                let result = match enabled {
                    Some(on) => apply_enabled(on, &bands).and_then(|()| if changed { save_bands(&bands) } else { Ok(()) }),
                    None => apply_bands(&bands),
                };
                if let Err(error) = result {
                    let _ = error_sender.send(format!("{error:#}"));
                }
            }
        });
        Self { sender, errors }
    }

    pub fn set_bands(&self, bands: &[Band]) {
        let _ = self.sender.send(Request::Bands(bands.to_vec()));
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
        let mut bands = default_bands();
        bands[0].gain = 1.5;
        let conf = render(&bands);
        let last = EQ_BANDS.len();
        assert!(conf.contains(&format!("input = \"eq_band_{last}:In\"")) && conf.contains("filter.smart = true"));
        assert!(conf.contains("\"Freq\" = 20000.0") && conf.contains("\"Gain\" = 1.5"));
        assert_eq!(conf.matches('{').count(), conf.matches('}').count());
    }

    #[test]
    fn parses_bands_and_legacy_gains() {
        let text = "466.2 4.000 -6.0\n1000.0 1.410 3.0\n";
        let bands = parse_bands(text).unwrap();
        assert_eq!(bands.len(), EQ_BANDS.len() + 1);
        let extra = bands.iter().find(|band| !band.is_fixed()).unwrap();
        assert_eq!((extra.hz, extra.q, extra.gain), (466.2, 4.0, -6.0));
        assert_eq!(bands.iter().find(|band| band.hz == 1000.0).unwrap().gain, 3.0);
        assert!(bands.windows(2).all(|pair| pair[0].hz < pair[1].hz));

        let legacy: String = (0..EQ_LEGACY_BANDS).map(|i| format!("{}\n", -(i as f32))).collect();
        let bands = parse_bands(&legacy).unwrap();
        assert_eq!(bands.len(), EQ_BANDS.len());
        assert_eq!(bands[EQ_LEGACY_BANDS - 1].gain, -(EQ_LEGACY_BANDS as f32 - 1.0));
        assert_eq!(bands[EQ_LEGACY_BANDS].gain, 0.0);

        assert_eq!(parse_bands("3.0\n"), None);
        assert_eq!(parse_bands("x y z\n"), None);
        assert_eq!(parse_bands("100 99 30\n").unwrap()[0].hz, EQ_BANDS[0]);
    }

    #[test]
    fn adds_or_selects_band() {
        let mut bands = default_bands();
        let index = add_band(&mut bands, 466.2).unwrap();
        assert_eq!((bands.len(), bands[index].hz), (EQ_BANDS.len() + 1, 466.2));
        assert!(bands.windows(2).all(|pair| pair[0].hz < pair[1].hz));
        let index = add_band(&mut bands, 1000.2).unwrap();
        assert_eq!((bands.len(), bands[index].hz), (EQ_BANDS.len() + 1, 1000.0));
        while bands.len() < EQ_MAX_BANDS {
            let hz = 100.0 + bands.len() as f32;
            add_band(&mut bands, hz).unwrap();
        }
        assert!(add_band(&mut bands, 5555.0).is_none());
    }

    #[test]
    fn reads_graph_from_conf() {
        let mut bands = default_bands();
        bands[0].gain = 5.0;
        assert_eq!(conf_layout(&render(&bands)), conf_layout(&render(&default_bands())));
        assert_eq!(conf_layout(&render(&bands)).len(), EQ_BANDS.len());
        add_band(&mut bands, 466.2);
        assert_ne!(conf_layout(&render(&bands)), conf_layout(&render(&default_bands())));
    }

    #[test]
    fn measures_width_and_props() {
        assert!((Band::new(1000.0).octaves() - 1.0).abs() < 0.01);
        assert_eq!(
            props(&[Band { hz: 50.0, q: 2.0, gain: -2.5 }]),
            "{ params = [ \"eq_band_1:Gain\" -2.5 \"eq_band_1:Q\" 2.000 ] }"
        );
    }
}
