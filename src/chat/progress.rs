//! A single status line while a provider is running. Nothing runs between turns.
use std::io::{self, IsTerminal, Write};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub(super) struct Progress {
    worker: Option<(Sender<()>, JoinHandle<()>)>,
    interactive: bool,
}

impl Progress {
    pub fn start(summary: bool) -> Self {
        let label = if summary { "Preparing summary" } else { "Generating response" };
        if !io::stdout().is_terminal() {
            println!("{label}...");
            return Self { worker: None, interactive: false };
        }
        let start = Instant::now();
        draw(label, 0, 0);
        let (stop, wait) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("chat-status".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let mut frame = 0;
                while matches!(wait.recv_timeout(Duration::from_millis(400)),
                    Err(mpsc::RecvTimeoutError::Timeout))
                {
                    frame = (frame + 1) % 3;
                    draw(label, frame, start.elapsed().as_secs());
                }
            })
            .ok()
            .map(|handle| (stop, handle));
        Self { worker, interactive: true }
    }
}

fn draw(label: &str, frame: usize, seconds: u64) {
    let mut out = io::stdout().lock();
    let dots = [".  ", ".. ", "..."][frame];
    let _ = write!(out, "\r{label}{dots}  {seconds}s");
    let _ = out.flush();
}

impl Drop for Progress {
    fn drop(&mut self) {
        if let Some((stop, handle)) = self.worker.take() {
            let _ = stop.send(());
            let _ = handle.join();
        }
        if self.interactive {
            let mut out = io::stdout().lock();
            let _ = crossterm::execute!(out, crossterm::cursor::MoveToColumn(0),
                crossterm::terminal::Clear(crossterm::terminal::ClearType::CurrentLine));
        }
    }
}
