//! Real-terminal backend: raw mode, alternate screen, hidden cursor, input, and
//! restoration on every exit path (normal, Ctrl-C, panic, SIGTERM/SIGHUP/SIGINT).

use crossterm::event::{self, Event as CtEvent, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, execute, terminal};
use std::io::{self, Write};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static TERMINATE: AtomicBool = AtomicBool::new(false);
static HOOKS: Once = Once::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Char(char),
    Quit,
    Resize(u16, u16),
}

pub struct Terminal {
    out: io::Stdout,
}

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        install_hooks();
        terminal::enable_raw_mode()?;
        let mut out = io::stdout();
        execute!(
            out,
            terminal::EnterAlternateScreen,
            cursor::Hide,
            terminal::DisableLineWrap,
            terminal::Clear(terminal::ClearType::All)
        )?;
        ACTIVE.store(true, Ordering::SeqCst);
        Ok(Self { out })
    }

    pub fn size() -> (u16, u16) {
        terminal::size().unwrap_or((80, 24))
    }

    /// One write + flush per frame.
    pub fn write_frame(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        self.out.write_all(bytes)?;
        self.out.flush()
    }

    /// Wait up to `timeout` for input. Returns at most one input.
    pub fn poll(&mut self, timeout: Duration) -> io::Result<Option<Input>> {
        if TERMINATE.load(Ordering::SeqCst) {
            return Ok(Some(Input::Quit));
        }
        if !event::poll(timeout)? {
            return Ok(None);
        }
        Ok(match event::read()? {
            CtEvent::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Char('c') | KeyCode::Char('d')
                    if k.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    Some(Input::Quit)
                }
                KeyCode::Esc | KeyCode::Char('q') => Some(Input::Quit),
                KeyCode::Char(c) => Some(Input::Char(c)),
                KeyCode::Enter => Some(Input::Char('\n')),
                _ => None,
            },
            CtEvent::Resize(c, r) => Some(Input::Resize(c, r)),
            _ => None,
        })
    }

    pub fn terminated() -> bool {
        TERMINATE.load(Ordering::SeqCst)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        restore();
    }
}

/// Restore the terminal. Idempotent and safe to call from a panic hook.
pub fn restore() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        let mut out = io::stdout();
        let _ = out.write_all(b"\x1b[?2026l\x1b[0m");
        let _ = execute!(
            out,
            terminal::EnableLineWrap,
            cursor::Show,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
        let _ = out.flush();
    }
}

fn install_hooks() {
    HOOKS.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore();
            prev(info);
        }));
        #[cfg(unix)]
        unsafe {
            extern "C" fn on_signal(_: libc::c_int) {
                // Only async-signal-safe work here: flag it; the main loop restores.
                TERMINATE.store(true, Ordering::SeqCst);
            }
            let h = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            libc::signal(libc::SIGTERM, h);
            libc::signal(libc::SIGHUP, h);
            libc::signal(libc::SIGINT, h);
        }
    });
}
