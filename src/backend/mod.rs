//! Backends run on their own thread and talk to the UI over channels.
//!
//! * [`signal`] is the real one (presage + libsignal).
//! * [`demo`] serves made-up data, for screenshots, tests and UI work without an account.

pub mod convert;
pub mod demo;
pub mod signal;

use std::sync::{mpsc, Arc, Mutex};

use crate::model::{Command, Event};

/// Called after every event so the UI wakes up (egui's `request_repaint`).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The UI side of a backend.
pub struct BackendHandle {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    events: mpsc::Receiver<Event>,
    waker: Arc<Mutex<Option<Waker>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// The backend side: where events go.
#[derive(Clone)]
pub struct EventSink {
    tx: mpsc::Sender<Event>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl EventSink {
    pub fn send(&self, event: Event) {
        if self.tx.send(event).is_ok() {
            if let Some(w) = self.waker.lock().ok().and_then(|w| w.clone()) {
                w();
            }
        }
    }
}

/// Creates the channel pair; the caller spawns the backend thread with the returned parts.
pub fn channel() -> (
    BackendHandle,
    EventSink,
    tokio::sync::mpsc::UnboundedReceiver<Command>,
) {
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (ev_tx, ev_rx) = mpsc::channel();
    let waker = Arc::new(Mutex::new(None));
    (
        BackendHandle {
            commands: cmd_tx,
            events: ev_rx,
            waker: waker.clone(),
            thread: None,
        },
        EventSink { tx: ev_tx, waker },
        cmd_rx,
    )
}

impl BackendHandle {
    pub fn set_waker(&self, waker: Waker) {
        if let Ok(mut w) = self.waker.lock() {
            *w = Some(waker);
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Blocks up to `timeout` for the next event. Used by the snapshot mode.
    pub fn recv_timeout(&self, timeout: std::time::Duration) -> Option<Event> {
        self.events.recv_timeout(timeout).ok()
    }

    pub(crate) fn with_thread(mut self, thread: std::thread::JoinHandle<()>) -> Self {
        self.thread = Some(thread);
        self
    }
}

impl Drop for BackendHandle {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        // Do not join: a backend blocked on the network must not hang the UI on exit.
        let _ = self.thread.take();
    }
}

/// A handle whose commands go nowhere. For tests and snapshots that feed events by hand.
pub fn detached() -> BackendHandle {
    channel().0
}
