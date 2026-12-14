use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Wrap};

use super::app::{App, Focus};
use crate::constants::{
    ACCENT, APP_NAME, BAD, CURSOR_BG, DB_TICK_STEP, EQ_INFO_HEIGHT, EQ_LABEL_WIDTH, EQ_MAX_DB, EQ_PANEL_WIDTH, FLOOR_DB, GUTTER, HEADER_HEIGHT,
    HOT_DB, HZ_TICKS, LOUD_SPL, MODERATE_SPL, MUTED, OK, WARM_DB, WARN,
};
use crate::{note, spectrum};

/// Desenha a tela inteira.
pub fn draw(frame: &mut Frame, app: &mut App) {
    let [main, eq] = Layout::horizontal([Constraint::Min(0), Constraint::Length(EQ_PANEL_WIDTH)]).areas(frame.area());
    draw_spectrum(frame, main, app);
    draw_eq(frame, eq, app);
}

fn pane_block(title: &str, focused: bool) -> Block<'static> {
    let color = if focused { ACCENT } else { MUTED };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .title(Span::styled(format!(" {title} "), Style::new().fg(color).bold()))
        .border_style(Style::new().fg(color))
}

/// Frequência com a nota mais próxima e o nível.
fn reading(hz: f32, db: f32) -> String {
    format!("{hz:8.1} Hz  {:<4} {db:6.1} dBFS", note::name(hz))
}

/// Estimativa do que chega ao ouvido, com cor pelo risco.
fn listening(app: &App) -> Span<'static> {
    match app.listening_spl() {
        None => Span::styled("escuta: lendo o volume…", Style::new().fg(MUTED)),
        Some(spl) if !spl.is_finite() || app.loudness_db <= FLOOR_DB => Span::styled("escuta: silêncio", Style::new().fg(MUTED)),
        Some(spl) if spl > LOUD_SPL => Span::styled(format!("escuta ≈ {spl:.0} dB SPL (estimativa) alto"), Style::new().fg(BAD).bold()),
        Some(spl) => {
            let color = if spl > MODERATE_SPL { WARN } else { OK };
            Span::styled(format!("escuta ≈ {spl:.0} dB SPL (estimativa)"), Style::new().fg(color))
        }
    }
}

fn level_color(db: f32) -> Color {
    if db > HOT_DB {
        BAD
    } else if db > WARM_DB {
        WARN
    } else {
        ACCENT
    }
}

fn draw_spectrum(frame: &mut Frame, area: Rect, app: &mut App) {
    let block = pane_block(APP_NAME, app.focus == Focus::Spectrum);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [header, plot, axis, footer] =
        Layout::vertical([Constraint::Length(HEADER_HEIGHT), Constraint::Min(1), Constraint::Length(1), Constraint::Length(1)])
            .areas(inner);
    let [gutter, bars] = Layout::horizontal([Constraint::Length(GUTTER), Constraint::Min(1)]).areas(plot);
    app.bars = bars;

    let peak = match app.peak {
        Some((hz, db)) if db > FLOOR_DB => Span::raw(reading(hz, db)),
        _ => Span::styled("silêncio", Style::new().fg(MUTED)),
    };
    let tone = if app.tone.is_some() {
        Span::styled(format!("tom ligado {:.0} dBFS", app.tone_db), Style::new().fg(OK).bold())
    } else {
        Span::styled(format!("tom desligado ({:.0} dBFS)", app.tone_db), Style::new().fg(MUTED))
    };
    let cursor_db = spectrum::level_at(&app.spectrum, app.cursor_hz);
    let lines = vec![
        Line::from(vec![Span::styled("pico   ", Style::new().fg(MUTED)), peak, Span::raw("   "), listening(app)]),
        Line::from(vec![
            Span::styled("cursor ", Style::new().fg(MUTED)),
            Span::raw(reading(app.cursor_hz, cursor_db)),
            Span::raw("   "),
            tone,
        ]),
    ];
    frame.render_widget(Paragraph::new(lines), header);

    draw_db_scale(frame.buffer_mut(), gutter);
    draw_bars(frame.buffer_mut(), bars, app);
    frame.render_widget(
        Paragraph::new(axis_line(bars.width)).fg(MUTED),
        Rect { x: bars.x, width: bars.width, ..axis },
    );

    let hint = match (&app.input, &app.error) {
        (Some(input), _) => Line::from(vec![
            Span::styled(if app.focus == Focus::Eq { "nova banda (Hz): " } else { "frequência (Hz): " }, Style::new().fg(ACCENT)),
            Span::raw(format!("{input}▏")),
            Span::styled("   Enter confirma · Esc cancela", Style::new().fg(MUTED)),
        ]),
        (None, Some(error)) => Line::styled(error.as_str(), Style::new().fg(BAD)),
        (None, None) if app.focus == Focus::Spectrum => {
            Line::styled("←/→ cursor (Shift 1 Hz) · f digita Hz · t tom · +/- volume · Tab EQ · q sair", Style::new().fg(MUTED))
        }
        (None, None) => Line::styled("↑/↓ banda · ←/→ ganho · [/] largura · 0 zera · f nova · x apaga · e liga · Tab espectro · q sair", Style::new().fg(MUTED)),
    };
    frame.render_widget(Paragraph::new(hint), footer);
}

/// dB por linha do gráfico.
fn db_per_row(rows: u16) -> f32 {
    -FLOOR_DB / rows as f32
}

fn draw_db_scale(buffer: &mut Buffer, area: Rect) {
    let mut last_row = None;
    let mut db = 0.0;
    while db >= FLOOR_DB {
        let row = ((-db / db_per_row(area.height)) as u16).min(area.height.saturating_sub(1));
        if last_row != Some(row) {
            buffer.set_string(area.x, area.y + row, format!("{db:>3.0}"), Style::new().fg(MUTED));
            last_row = Some(row);
        }
        db -= DB_TICK_STEP;
    }
}

fn draw_bars(buffer: &mut Buffer, area: Rect, app: &App) {
    let step = db_per_row(area.height);
    let cursor_col = spectrum::col_of_hz(app.cursor_hz, area.width);
    for (col, level) in spectrum::bands(&app.spectrum, area.width).into_iter().enumerate() {
        let col = col as u16;
        let height = (level - FLOOR_DB) / step;
        for k in 0..area.height {
            let cell = &mut buffer[(area.x + col, area.bottom() - 1 - k)];
            let fill = height - k as f32;
            if fill >= 0.5 {
                cell.set_symbol(if fill >= 1.0 { "█" } else { "▄" }).set_fg(level_color(FLOOR_DB + (k + 1) as f32 * step));
            }
            if col == cursor_col {
                cell.set_bg(CURSOR_BG);
            }
        }
    }
}

/// Rótulo curto de uma frequência.
fn hz_label(hz: f32) -> String {
    let (value, suffix) = if hz >= 1000.0 { (hz / 1000.0, "k") } else { (hz, "") };
    let text = format!("{value:.1}");
    format!("{}{suffix}", text.strip_suffix(".0").unwrap_or(&text))
}

/// Rótulos de frequência sob as barras, sem se sobrepor; o último encosta na borda direita.
fn axis_line(width: u16) -> String {
    let mut axis = vec![' '; width as usize];
    for tick in HZ_TICKS {
        let label: Vec<char> = hz_label(tick as f32).chars().collect();
        let Some(last_start) = axis.len().checked_sub(label.len()) else { continue };
        let start = (spectrum::col_of_hz(tick as f32, width) as usize).min(last_start);
        let end = start + label.len();
        if axis[start.saturating_sub(1)..(end + 1).min(axis.len())].iter().all(|&c| c == ' ') {
            axis[start..end].copy_from_slice(&label);
        }
    }
    axis.into_iter().collect()
}

/// Barra horizontal do ganho com o zero no meio.
fn slider(gain: f32, width: usize) -> String {
    let half = width / 2;
    let marker = (half as f32 + gain / EQ_MAX_DB * half as f32).round() as usize;
    (0..=2 * half).map(|i| if i == marker { '●' } else if i == half { '┼' } else { '─' }).collect()
}

fn draw_eq(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Eq;
    let state = if app.eq_on { "ligado" } else { "desligado" };
    let block = pane_block(&format!("equalizador · {state}"), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [list, info] = Layout::vertical([Constraint::Min(1), Constraint::Length(EQ_INFO_HEIGHT)]).areas(inner);

    let slider_width = (list.width as usize).saturating_sub(EQ_LABEL_WIDTH);
    let lines: Vec<Line> = app
        .bands
        .iter()
        .enumerate()
        .map(|(i, band)| {
            let style = match (focused && i == app.band, band.gain != 0.0) {
                (true, _) => Style::new().fg(ACCENT).bold(),
                (false, true) => Style::new(),
                (false, false) => Style::new().fg(MUTED),
            };
            let mark = if band.is_fixed() { ' ' } else { '*' };
            Line::styled(format!("{mark}{:>6} Hz {} {:+5.1}", hz_label(band.hz), slider(band.gain, slider_width), band.gain), style)
        })
        .collect();
    // Rola a lista para a banda selecionada sempre aparecer.
    let scroll = (app.band + 1).saturating_sub(list.height as usize) as u16;
    frame.render_widget(Paragraph::new(lines).scroll((scroll, 0)), list);

    let selected = app.bands[app.band];
    let kind = if selected.is_fixed() { "fixa" } else { "extra (*; x apaga)" };
    let text = vec![
        Line::styled(
            format!("{:.1} Hz · Q {:.2} · {:.2} oitava · {kind}", selected.hz, selected.q, selected.octaves()),
            Style::new().fg(if focused { ACCENT } else { MUTED }),
        ),
        if app.eq_on {
            Line::styled("vale para todo o som do PC, mesmo com o pfrequa fechado. e desliga.", Style::new().fg(OK))
        } else {
            Line::styled("desligado: as bandas ficam salvas. e liga para todo o PC.", Style::new().fg(MUTED))
        },
    ];
    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), info);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_axis_up_to_20k() {
        let axis = axis_line(80);
        assert_eq!(axis.chars().count(), 80);
        assert!(axis.trim_end().ends_with("20k"), "{axis}");
        assert!(axis.contains("1k") && axis.contains("50"));
        assert!(axis_line(1).chars().all(|c| c == ' '));
    }

    #[test]
    fn slider_marks_gain() {
        assert_eq!(slider(0.0, 4), "──●──");
        assert_eq!(slider(EQ_MAX_DB, 4), "──┼─●");
        assert_eq!(slider(-EQ_MAX_DB, 4), "●─┼──");
    }

    #[test]
    fn labels_hz() {
        assert_eq!(hz_label(16_000.0), "16k");
        assert_eq!(hz_label(31.0), "31");
        assert_eq!(hz_label(466.2), "466.2");
        assert_eq!(hz_label(1250.0), "1.2k");
    }
}
