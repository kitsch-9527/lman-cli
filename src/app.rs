use std::time::Duration;

use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use ratatui::DefaultTerminal;

use crate::state::AppState;
use crate::ui;

pub fn run() -> Result<()> {
    let mut app = AppState::bootstrap()?;

    enable_raw_mode().context("启用 raw mode 失败")?;
    let mut terminal = ratatui::init();
    let run_result = run_app(&mut terminal, &mut app);
    ratatui::restore();
    disable_raw_mode().context("关闭 raw mode 失败")?;
    run_result
}

fn run_app(terminal: &mut DefaultTerminal, app: &mut AppState) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| ui::render(frame, app))?;
        if event::poll(Duration::from_millis(100)).context("事件轮询失败")? {
            let Event::Key(key) = event::read().context("读取按键失败")? else {
                continue;
            };
            if key.kind == KeyEventKind::Press {
                app.on_key(key.code);
            }
        }
    }
    Ok(())
}
