mod app;
mod ui;

use std::time::Duration;

use anyhow::Result;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;

use crate::capture;
use crate::constants::FRAME;
use app::App;

/// Abre a interface até o usuário sair.
pub fn run(spl_full_scale: f32) -> Result<()> {
    let mut app = App::new(capture::start()?, spl_full_scale);
    // ratatui::init também restaura o terminal em panic.
    let mut terminal = ratatui::init();
    let result = execute!(std::io::stdout(), EnableMouseCapture).map_err(Into::into).and_then(|_| event_loop(&mut terminal, &mut app));
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    loop {
        app.tick();
        terminal.draw(|frame| ui::draw(frame, app))?;
        if app.quit {
            return Ok(());
        }
        // Trata tudo o que chegou antes do próximo quadro; o mouse gera um evento por movimento.
        let mut wait = FRAME;
        while event::poll(wait)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key),
                Event::Mouse(mouse) => app.on_mouse(mouse),
                _ => {}
            }
            wait = Duration::ZERO;
        }
    }
}
