use std::time::Duration;

use ratatui::style::Color;

/// Nome do programa, usado no título.
pub const APP_NAME: &str = "pfrequa";

/// Taxa de amostragem da captura e do tom.
pub const SAMPLE_RATE: u32 = 48_000;
/// Amostras por FFT.
pub const FFT_SIZE: usize = 8192;
/// Amostras novas entre duas FFTs.
pub const HOP: usize = 1024;
/// Latência pedida ao `parec` e ao `pacat`.
pub const LATENCY_MS: &str = "20";
/// Bytes por amostra.
pub const SAMPLE_BYTES: usize = 4;

/// Menor frequência mostrada.
pub const MIN_HZ: f32 = 20.0;
/// Maior frequência mostrada.
pub const MAX_HZ: f32 = 20_000.0;
/// Nível na base das barras, em dBFS.
pub const FLOOR_DB: f32 = -90.0;
/// Amplitude mínima antes de converter para dB.
pub const MIN_AMPLITUDE: f32 = 1e-12;
/// Queda das barras por segundo, em dB.
pub const DECAY_DB_PER_SEC: f32 = 48.0;
/// Rótulos do eixo de frequência.
pub const HZ_TICKS: [u32; 9] = [50, 100, 200, 500, 1000, 2000, 5000, 10_000, 20_000];
/// Intervalo entre rótulos do eixo de dB.
pub const DB_TICK_STEP: f32 = 10.0;
/// Acima deste nível a barra fica vermelha.
pub const HOT_DB: f32 = -12.0;
/// Acima deste nível a barra fica amarela.
pub const WARM_DB: f32 = -30.0;
/// Nomes das notas a partir de dó.
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// dB SPL padrão que o fone produz com o sinal no máximo e o volume em 100%.
pub const DEFAULT_SPL_FULL_SCALE: f32 = 100.0;
/// Tempo para a estimativa de escuta acompanhar uma mudança.
pub const LOUDNESS_TIME_CONSTANT: f32 = 0.5;
/// Acima deste nível a escuta fica vermelha e marcada como alta.
pub const LOUD_SPL: f32 = 85.0;
/// Acima deste nível a escuta fica amarela.
pub const MODERATE_SPL: f32 = 70.0;
/// Intervalo entre leituras do volume do sistema.
pub const VOLUME_POLL: Duration = Duration::from_secs(1);
/// Expoente da escala cúbica de volume do PipeWire.
pub const VOLUME_CURVE_EXPONENT: f32 = 3.0;

/// Frequência inicial do cursor.
pub const DEFAULT_CURSOR_HZ: f32 = 440.0;
/// Passo fino do cursor, em Hz.
pub const FINE_STEP_HZ: f32 = 1.0;
/// Razão de frequência de um semitom.
pub const SEMITONE: f32 = 1.059_463_1;
/// Semitons por oitava.
pub const SEMITONES_PER_OCTAVE: f32 = 12.0;
/// Frequência do lá de referência.
pub const A4_HZ: f32 = 440.0;
/// Número MIDI do lá de referência.
pub const A4_MIDI: i32 = 69;
/// Algarismos máximos ao digitar uma frequência.
pub const MAX_INPUT_CHARS: usize = 8;

/// Volume inicial do tom, em dBFS.
pub const TONE_DEFAULT_DB: f32 = -24.0;
/// Volume mínimo do tom, em dBFS.
pub const TONE_MIN_DB: f32 = -60.0;
/// Volume máximo do tom, em dBFS.
pub const TONE_MAX_DB: f32 = -6.0;
/// Passo do volume do tom, em dB.
pub const TONE_STEP_DB: f32 = 3.0;
/// Amostras do tom escritas por vez.
pub const TONE_CHUNK: usize = 480;
/// Quanto áudio do tom fica à frente do relógio.
pub const TONE_LEAD: Duration = Duration::from_millis(40);
/// Fração por amostra que o ganho do tom anda até o alvo.
pub const TONE_RAMP: f32 = 0.002;
/// Ganho abaixo do qual o tom é considerado mudo.
pub const TONE_SILENT: f32 = 1e-4;

/// Centro de cada banda fixa do equalizador, em Hz.
pub const EQ_BANDS: [f32; 11] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0, 20_000.0];
/// Bandas do formato antigo do arquivo, que só tinha um ganho por linha.
pub const EQ_LEGACY_BANDS: usize = 10;
/// Máximo de bandas, fixas e extras.
pub const EQ_MAX_BANDS: usize = 24;
/// Q inicial das bandas.
pub const EQ_Q: f32 = 1.41;
/// Menor Q (banda mais larga).
pub const EQ_MIN_Q: f32 = 0.3;
/// Maior Q (banda mais estreita).
pub const EQ_MAX_Q: f32 = 30.0;
/// Fator do Q a cada passo de largura.
pub const EQ_Q_STEP: f32 = 1.25;
/// Distância em Hz abaixo da qual duas bandas são a mesma.
pub const EQ_SAME_BAND_HZ: f32 = 0.5;
/// Ganho máximo de uma banda, em dB (para cima e para baixo).
pub const EQ_MAX_DB: f32 = 12.0;
/// Passo do ganho de uma banda, em dB.
pub const EQ_STEP_DB: f32 = 1.0;
/// Nome do nó de entrada do equalizador no PipeWire.
pub const EQ_NODE: &str = "pfrequa_eq";
/// Arquivo de configuração do equalizador no filter-chain.
pub const EQ_CONF: &str = "pfrequa-eq.conf";
/// Arquivo com as bandas do equalizador.
pub const EQ_GAINS_FILE: &str = "gains";
/// Serviço de usuário do PipeWire que carrega o equalizador.
pub const EQ_SERVICE: &str = "filter-chain.service";
/// Largura do painel do equalizador.
pub const EQ_PANEL_WIDTH: u16 = 40;
/// Colunas de cada linha do equalizador fora a barra.
pub const EQ_LABEL_WIDTH: usize = 18;
/// Linhas de texto abaixo das bandas.
pub const EQ_INFO_HEIGHT: u16 = 4;

/// Intervalo entre quadros.
pub const FRAME: Duration = Duration::from_millis(16);
/// Largura da coluna com a escala de dB.
pub const GUTTER: u16 = 4;
/// Linhas do cabeçalho.
pub const HEADER_HEIGHT: u16 = 2;

/// Cor de destaque.
pub const ACCENT: Color = Color::Cyan;
/// Cor de texto apagado.
pub const MUTED: Color = Color::DarkGray;
/// Cor de sucesso e do tom ligado.
pub const OK: Color = Color::Green;
/// Cor de erro e de nível alto.
pub const BAD: Color = Color::Red;
/// Cor de aviso e de nível médio.
pub const WARN: Color = Color::Yellow;
/// Fundo da coluna do cursor.
pub const CURSOR_BG: Color = Color::Rgb(40, 46, 60);
