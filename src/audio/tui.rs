#![allow(warnings)]

use std::io::{self, stdout};

use color_eyre::{Result};
use ratatui::{
    DefaultTerminal,
    Frame,
    Terminal,
    crossterm::{
        event::{self,Event}, execute, terminal::{EnterAlternateScreen, enable_raw_mode}
    },
    prelude::*,
    style::Color,
    widgets::{Block,Borders},
};

pub fn ui() -> Result<()> {
    color_eyre::install()?;
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout,EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    let result = run(terminal);
    ratatui::restore();
    return Ok(());
}

fn run(mut terminal: DefaultTerminal) -> Result<()> {
    loop {
        terminal.draw(render)?;
        if matches!(event::read()?, Event::Key(_)) {
            break Ok(());
        }
    }
}

fn render(frame: &mut Frame) {
    let area = frame.area();
    let bg = Block::default()
        .style(Style::default().bg(Color::Rgb(200, 30, 30)));
    frame.render_widget(bg, area);
    frame.render_widget("hello world", frame.area());
}
