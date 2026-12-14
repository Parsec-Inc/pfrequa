use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use crate::constants::{
    DECAY_DB_PER_SEC, DEFAULT_CURSOR_HZ, EQ_MAX_BANDS, EQ_MAX_DB, EQ_MAX_Q, EQ_MIN_Q, EQ_Q_STEP, EQ_STEP_DB, LOUDNESS_TIME_CONSTANT, FFT_SIZE, FINE_STEP_HZ, FLOOR_DB, MAX_HZ,
    MAX_INPUT_CHARS, MIN_HZ, SEMITONE, TONE_DEFAULT_DB, TONE_MAX_DB, TONE_MIN_DB, TONE_STEP_DB,
};
use crate::capture::Frame;
use crate::eq::{self, Band, Equalizer};
use crate::spectrum;
use crate::tone::Tone;
use crate::volume;

/// Painel com o foco do teclado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Spectrum,
    Eq,
}

/// Estado da interface.
pub struct App {
    frames: Receiver<Frame>,
    volumes: Receiver<f32>,
    last_tick: Instant,
    /// dBFS por bin, com queda suave.
    pub spectrum: Vec<f32>,
    /// Frequência e nível mais altos do último quadro.
    pub peak: Option<(f32, f32)>,
    /// Nível médio do som, suavizado, em dBFS.
    pub loudness_db: f32,
    /// Volume da saída padrão em dB, quando já lido.
    pub volume_db: Option<f32>,
    pub spl_full_scale: f32,
    pub cursor_hz: f32,
    pub tone: Option<Tone>,
    pub tone_db: f32,
    pub bands: Vec<Band>,
    /// Banda selecionada no equalizador.
    pub band: usize,
    pub eq_on: bool,
    /// Liga/desliga pedido e ainda não visto no disco.
    eq_pending: bool,
    equalizer: Equalizer,
    pub focus: Focus,
    /// Frequência sendo digitada.
    pub input: Option<String>,
    pub error: Option<String>,
    pub quit: bool,
    /// Área das barras no último desenho, para o mouse.
    pub bars: Rect,
}

impl App {
    pub fn new(frames: Receiver<Frame>, spl_full_scale: f32) -> Self {
        let bands = eq::load_bands();
        Self {
            frames,
            volumes: volume::watch(),
            last_tick: Instant::now(),
            spectrum: vec![FLOOR_DB; FFT_SIZE / 2 + 1],
            peak: None,
            loudness_db: FLOOR_DB,
            volume_db: None,
            spl_full_scale,
            cursor_hz: DEFAULT_CURSOR_HZ,
            tone: None,
            tone_db: TONE_DEFAULT_DB,
            equalizer: Equalizer::spawn(bands.clone()),
            bands,
            band: 0,
            eq_on: eq::is_enabled(),
            eq_pending: false,
            focus: Focus::Spectrum,
            input: None,
            error: None,
            quit: false,
            bars: Rect::default(),
        }
    }

    /// Junta o espectro mais novo e deixa as barras caírem com o tempo.
    pub fn tick(&mut self) {
        let elapsed = self.last_tick.elapsed().as_secs_f32();
        let decay = DECAY_DB_PER_SEC * elapsed;
        self.last_tick = Instant::now();
        let mut newest = None;
        loop {
            match self.frames.try_recv() {
                Ok(frame) => newest = Some(frame),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.error.get_or_insert_with(|| "a captura do áudio parou".into());
                    break;
                }
            }
        }
        for level in &mut self.spectrum {
            *level = (*level - decay).max(FLOOR_DB);
        }
        if let Some(frame) = newest {
            self.peak = Some(spectrum::peak(&frame.spectrum));
            for (shown, level) in self.spectrum.iter_mut().zip(frame.spectrum) {
                *shown = shown.max(level);
            }
            let follow = 1.0 - (-elapsed / LOUDNESS_TIME_CONSTANT).exp();
            self.loudness_db += (frame.rms_db.max(FLOOR_DB) - self.loudness_db) * follow;
        }
        if let Some(volume_db) = self.volumes.try_iter().last() {
            self.volume_db = Some(volume_db);
        }
        if let Ok(error) = self.equalizer.errors.try_recv() {
            self.error = Some(error);
            self.eq_pending = false;
        }
        // Acompanha o disco: outra janela do pfrequa pode ter ligado ou desligado.
        let on_disk = eq::is_enabled();
        if !self.eq_pending || on_disk == self.eq_on {
            self.eq_on = on_disk;
            self.eq_pending = false;
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        self.error = None;
        if self.input.is_some() {
            self.on_input_key(key.code);
            return;
        }
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match (self.focus, key.code) {
            (_, KeyCode::Char('c')) if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit = true,
            (_, KeyCode::Char('q') | KeyCode::Esc) => self.quit = true,
            (_, KeyCode::Tab | KeyCode::BackTab) => {
                self.focus = if self.focus == Focus::Spectrum { Focus::Eq } else { Focus::Spectrum }
            }
            (_, KeyCode::Char('t')) => self.toggle_tone(),
            (_, KeyCode::Char('f')) => self.input = Some(String::new()),
            (_, KeyCode::Char('e')) => self.toggle_eq(),
            (_, KeyCode::Char('+' | '=')) => self.change_tone_db(TONE_STEP_DB),
            (_, KeyCode::Char('-')) => self.change_tone_db(-TONE_STEP_DB),
            (Focus::Spectrum, KeyCode::Left) => self.set_cursor(if shift { self.cursor_hz - FINE_STEP_HZ } else { self.cursor_hz / SEMITONE }),
            (Focus::Spectrum, KeyCode::Right) => self.set_cursor(if shift { self.cursor_hz + FINE_STEP_HZ } else { self.cursor_hz * SEMITONE }),
            (Focus::Eq, KeyCode::Up) => self.band = self.band.saturating_sub(1),
            (Focus::Eq, KeyCode::Down) => self.band = (self.band + 1).min(self.bands.len() - 1),
            (Focus::Eq, KeyCode::Left) => self.edit_band(|band| band.gain = (band.gain - EQ_STEP_DB).max(-EQ_MAX_DB)),
            (Focus::Eq, KeyCode::Right) => self.edit_band(|band| band.gain = (band.gain + EQ_STEP_DB).min(EQ_MAX_DB)),
            (Focus::Eq, KeyCode::Char('0')) => self.edit_band(|band| band.gain = 0.0),
            (Focus::Eq, KeyCode::Char('[')) => self.edit_band(|band| band.q = (band.q / EQ_Q_STEP).max(EQ_MIN_Q)),
            (Focus::Eq, KeyCode::Char(']')) => self.edit_band(|band| band.q = (band.q * EQ_Q_STEP).min(EQ_MAX_Q)),
            (Focus::Eq, KeyCode::Char('x') | KeyCode::Delete) => self.remove_band(),
            _ => {}
        }
    }

    fn on_input_key(&mut self, code: KeyCode) {
        let Some(input) = &mut self.input else { return };
        match code {
            KeyCode::Char(c) if (c.is_ascii_digit() || c == '.') && input.len() < MAX_INPUT_CHARS => input.push(c),
            KeyCode::Backspace => {
                input.pop();
            }
            KeyCode::Enter => {
                match input.parse::<f32>() {
                    Ok(hz) if (MIN_HZ..=MAX_HZ).contains(&hz) => {
                        if self.focus == Focus::Eq {
                            self.add_band(hz)
                        } else {
                            self.set_cursor(hz)
                        }
                    }
                    _ => self.error = Some(format!("frequência inválida: use de {MIN_HZ} a {MAX_HZ} Hz")),
                }
                self.input = None;
            }
            KeyCode::Esc => self.input = None,
            _ => {}
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        let pressed = matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left));
        if pressed && self.bars.contains(Position::new(mouse.column, mouse.row)) {
            self.focus = Focus::Spectrum;
            self.set_cursor(spectrum::hz_at_col(mouse.column - self.bars.x, self.bars.width));
        }
    }

    /// Estimativa do nível no ouvido, em dB SPL, quando o volume já é conhecido.
    pub fn listening_spl(&self) -> Option<f32> {
        self.volume_db.map(|volume_db| self.spl_full_scale + self.loudness_db + volume_db)
    }

    fn set_cursor(&mut self, hz: f32) {
        self.cursor_hz = hz.clamp(MIN_HZ, MAX_HZ);
        if let Some(tone) = &self.tone {
            tone.set_hz(self.cursor_hz);
        }
    }

    fn toggle_tone(&mut self) {
        // Descartar o tom faz o fade de saída.
        if self.tone.take().is_none() {
            match Tone::start(self.cursor_hz, self.tone_db) {
                Ok(tone) => self.tone = Some(tone),
                Err(error) => self.error = Some(format!("{error:#}")),
            }
        }
    }

    fn change_tone_db(&mut self, delta: f32) {
        self.tone_db = (self.tone_db + delta).clamp(TONE_MIN_DB, TONE_MAX_DB);
        if let Some(tone) = &self.tone {
            tone.set_db(self.tone_db);
        }
    }

    fn edit_band(&mut self, edit: impl FnOnce(&mut Band)) {
        let before = self.bands[self.band];
        edit(&mut self.bands[self.band]);
        if self.bands[self.band] != before {
            self.equalizer.set_bands(&self.bands);
        }
    }

    /// Seleciona a banda em `hz`, criando-a se não existir.
    fn add_band(&mut self, hz: f32) {
        let count = self.bands.len();
        match eq::add_band(&mut self.bands, hz) {
            Some(index) => {
                self.band = index;
                if self.bands.len() != count {
                    self.equalizer.set_bands(&self.bands);
                }
            }
            None => self.error = Some(format!("o equalizador já tem {EQ_MAX_BANDS} bandas; apague uma extra com x")),
        }
    }

    fn remove_band(&mut self) {
        if self.bands[self.band].is_fixed() {
            self.error = Some("as bandas fixas não podem ser apagadas; 0 zera o ganho".into());
            return;
        }
        self.bands.remove(self.band);
        self.band = self.band.min(self.bands.len() - 1);
        self.equalizer.set_bands(&self.bands);
    }

    fn toggle_eq(&mut self) {
        self.eq_on = !self.eq_on;
        self.eq_pending = true;
        self.equalizer.set_enabled(self.eq_on);
    }
}
