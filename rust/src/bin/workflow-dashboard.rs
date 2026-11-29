//! Independent socket visualizer. Closing this process never owns engine lifetime.
use crossterm::{
    ExecutableCommand,
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use scientific_workflow::client::RunClient;
use std::{
    io::{self, Write},
    time::Duration,
};
struct Terminal;
impl Terminal {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut out = io::stdout();
        out.execute(EnterAlternateScreen)?.execute(Hide)?;
        Ok(Self)
    }
}
impl Drop for Terminal {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = out.execute(Show);
        let _ = out.execute(LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("workflow-dashboard: {error}");
        std::process::exit(1);
    }
}
fn run() -> io::Result<()> {
    let socket = std::env::args()
        .nth(1)
        .ok_or_else(|| io::Error::other("usage: workflow-dashboard SOCKET"))?;
    let client = RunClient::connect(socket)?;
    let _terminal = Terminal::enter()?;
    let mut cursor = 0;
    let mut messages = std::collections::VecDeque::new();
    let mut last = None;
    let mut offset = 0usize;
    let mut page_size = 1usize;
    loop {
        let connection = match client.events(cursor) {
            Ok(response) => {
                for event in response.events {
                    cursor = event.sequence;
                    if matches!(
                        event.kind.as_str(),
                        "program_log" | "task_failed" | "resource_policy" | "engine_failed"
                    ) {
                        messages.push_back(format!("{} {}", event.kind, event.data));
                        while messages.len() > 8 {
                            messages.pop_front();
                        }
                    }
                }
                last = Some(response.status);
                "connected"
            }
            Err(_) => "disconnected; showing last observation",
        };
        let mut out = io::stdout();
        out.execute(MoveTo(0, 0))?.execute(Clear(ClearType::All))?;
        if let Some(status) = &last {
            writeln!(out, "Scientific Workflow  {}\r", status.run_id)?;
            writeln!(
                out,
                "{:?} | {} | observed {} | seq {}\r",
                status.outcome, connection, status.updated_at, status.sequence
            )?;
            writeln!(
                out,
                "study {} | pause {} | active {:.1}s | wall {:.1}s\r",
                status.study.as_deref().unwrap_or("—"),
                status.pause_reason.as_deref().unwrap_or("—"),
                status.active_ms as f64 / 1000.,
                status.wall_ms as f64 / 1000.
            )?;
            writeln!(out, "allocations {}\r", status.allocations)?;
            let (_, height) = terminal::size()?;
            page_size = usize::from(height.saturating_sub(16)).max(1);
            offset = offset.min(status.tasks.len().saturating_sub(1) / page_size * page_size);
            for (id, task) in status.tasks.iter().skip(offset).take(page_size) {
                writeln!(
                    out,
                    "{}  {}  {}/{}  ETA {}s\r",
                    id,
                    task["event"].as_str().unwrap_or("?"),
                    task.get("iteration")
                        .or_else(|| task.get("completed"))
                        .unwrap_or(&serde_json::Value::Null),
                    task.get("target_iteration")
                        .or_else(|| task.get("total"))
                        .unwrap_or(&serde_json::Value::Null),
                    task["eta_seconds"]
                )?;
            }
            if let Some(message) = &status.message {
                writeln!(out, "{message}\r")?;
            }
        }
        for message in &messages {
            writeln!(out, "{message}\r")?;
        }
        writeln!(
            out,
            "q detach | p pause | r resume | c cancel | PgUp/PgDn tasks\r"
        )?;
        out.flush()?;
        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::PageDown => offset = offset.saturating_add(page_size),
                KeyCode::PageUp => offset = offset.saturating_sub(page_size),
                KeyCode::Char('p') => {
                    let _ = client.pause();
                }
                KeyCode::Char('r') => {
                    let _ = client.resume();
                }
                KeyCode::Char('c') => {
                    let _ = client.cancel();
                }
                _ => {}
            }
        }
    }
    Ok(())
}
