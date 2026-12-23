//! Registry of in-flight streaming generations, keyed by chat session, so
//! `stop_generation` can cancel one mid-stream and refreshed pages / second
//! tabs can seamlessly re-attach to the live token stream without losing or
//! duplicating a single token.

use crate::models::message::ActiveGenerationInfo;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::{broadcast, watch};
use uuid::Uuid;

const BROADCAST_CAPACITY: usize = 1024;

#[derive(Default)]
struct LiveBuffer {
    accumulated: String,
    terminal_frame: Option<String>,
}

struct Entry {
    generation_id: Uuid,
    cancel_tx: watch::Sender<bool>,
    provider_id: Uuid,
    model: String,
    buffer: Arc<Mutex<LiveBuffer>>,
    broadcast_tx: broadcast::Sender<String>,
}

/// Handle used by the background generation task to append streamed tokens and
/// broadcast them atomically to any attached clients (initial or re-attached).
#[derive(Clone)]
pub struct LivePublisher {
    buffer: Arc<Mutex<LiveBuffer>>,
    broadcast_tx: broadcast::Sender<String>,
}

impl LivePublisher {
    /// Record an assistant text chunk and broadcast it to all live listeners.
    pub fn push_chunk(&self, chunk: &str) {
        let mut buf = self.buffer.lock().expect("live buffer poisoned");
        buf.accumulated.push_str(chunk);
        let _ = self.broadcast_tx.send(chunk.to_string());
    }

    /// Record the terminal control frame and broadcast it to all live listeners.
    pub fn push_terminal(&self, frame: &str) {
        let mut buf = self.buffer.lock().expect("live buffer poisoned");
        buf.terminal_frame = Some(frame.to_string());
        let _ = self.broadcast_tx.send(frame.to_string());
    }
}

/// Snapshot + live subscription returned when a client attaches to an in-flight
/// generation (e.g. after refreshing the browser mid-reply).
pub struct LiveSubscription {
    pub snapshot: String,
    pub terminal_frame: Option<String>,
    pub rx: broadcast::Receiver<String>,
}

static ACTIVE: OnceLock<Mutex<HashMap<Uuid, Entry>>> = OnceLock::new();

fn active() -> &'static Mutex<HashMap<Uuid, Entry>> {
    ACTIVE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Register a new generation for a session, cancelling any generation already
/// running for it. Returns the generation id (pass it to [`finish`]), the
/// cancellation receiver, and a [`LivePublisher`] for streaming chunks.
pub fn begin(
    session_id: Uuid,
    provider_id: Uuid,
    model: String,
) -> (Uuid, watch::Receiver<bool>, LivePublisher) {
    let generation_id = Uuid::new_v4();
    let (cancel_tx, cancel_rx) = watch::channel(false);
    let (broadcast_tx, _) = broadcast::channel(BROADCAST_CAPACITY);
    let buffer = Arc::new(Mutex::new(LiveBuffer::default()));
    let publisher = LivePublisher {
        buffer: buffer.clone(),
        broadcast_tx: broadcast_tx.clone(),
    };

    let mut map = active().lock().expect("generation registry poisoned");
    if let Some(old) = map.insert(
        session_id,
        Entry {
            generation_id,
            cancel_tx,
            provider_id,
            model,
            buffer,
            broadcast_tx,
        },
    ) {
        let _ = old.cancel_tx.send(true);
    }
    (generation_id, cancel_rx, publisher)
}

/// Return metadata for an active generation on `session_id`, if one is running.
pub fn active_info(session_id: Uuid) -> Option<ActiveGenerationInfo> {
    let map = active().lock().expect("generation registry poisoned");
    map.get(&session_id).map(|entry| ActiveGenerationInfo {
        model: entry.model.clone(),
        provider_id: entry.provider_id,
    })
}

/// Atomically snapshot all chunks streamed so far and subscribe to subsequent
/// chunks for `session_id`. Because both [`LivePublisher::push_chunk`] and this
/// function synchronize on the same buffer mutex, callers never miss or
/// duplicate chunks across the handoff boundary.
pub fn subscribe(session_id: Uuid) -> Option<LiveSubscription> {
    let (buffer, broadcast_tx) = {
        let map = active().lock().expect("generation registry poisoned");
        let entry = map.get(&session_id)?;
        (entry.buffer.clone(), entry.broadcast_tx.clone())
    };
    let buf = buffer.lock().expect("live buffer poisoned");
    let rx = broadcast_tx.subscribe();
    Some(LiveSubscription {
        snapshot: buf.accumulated.clone(),
        terminal_frame: buf.terminal_frame.clone(),
        rx,
    })
}

/// Remove a generation from the registry once its stream ends (naturally or
/// after cancellation). No-op if a newer generation has replaced this one.
pub fn finish(session_id: Uuid, generation_id: Uuid) {
    let mut map = active().lock().expect("generation registry poisoned");
    if map.get(&session_id).map(|e| e.generation_id) == Some(generation_id) {
        map.remove(&session_id);
    }
}

/// RAII wrapper around [`finish`]: deregisters the generation when dropped,
/// which also covers streams that end unexpectedly and would otherwise leave a
/// stale registry entry.
pub struct FinishGuard {
    session_id: Uuid,
    generation_id: Uuid,
}

impl FinishGuard {
    pub fn new(session_id: Uuid, generation_id: Uuid) -> Self {
        Self {
            session_id,
            generation_id,
        }
    }
}

impl Drop for FinishGuard {
    fn drop(&mut self) {
        finish(self.session_id, self.generation_id);
    }
}

/// Request cancellation of the session's active generation, if any. Returns
/// whether a generation was active.
pub fn cancel(session_id: Uuid) -> bool {
    let map = active().lock().expect("generation registry poisoned");
    match map.get(&session_id) {
        Some(entry) => {
            let _ = entry.cancel_tx.send(true);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_signals_the_active_generation() {
        let session = Uuid::new_v4();
        let provider = Uuid::new_v4();
        let (gen_id, rx, _pub) = begin(session, provider, "llama3".to_string());

        assert!(cancel(session));
        assert!(*rx.borrow());
        assert_eq!(
            active_info(session),
            Some(ActiveGenerationInfo {
                model: "llama3".to_string(),
                provider_id: provider,
            })
        );

        finish(session, gen_id);
        assert!(!cancel(session), "no active generation after finish");
        assert!(active_info(session).is_none());
    }

    #[test]
    fn new_generation_cancels_and_replaces_previous() {
        let session = Uuid::new_v4();
        let provider = Uuid::new_v4();
        let (old_id, old_rx, _old_pub) = begin(session, provider, "m1".to_string());
        let (new_id, new_rx, _new_pub) = begin(session, provider, "m2".to_string());

        assert!(old_rx.has_changed().is_err() || *old_rx.borrow());
        assert!(!*new_rx.borrow());

        // The old stream finishing must not evict the new entry.
        finish(session, old_id);
        assert!(cancel(session));
        assert!(*new_rx.borrow());

        finish(session, new_id);
    }

    #[test]
    fn cancel_without_active_generation_returns_false() {
        assert!(!cancel(Uuid::new_v4()));
    }

    #[test]
    fn subscribe_snapshots_prior_text_and_receives_future_chunks_without_duplication() {
        let session = Uuid::new_v4();
        let provider = Uuid::new_v4();
        let (gen_id, _rx, publisher) = begin(session, provider, "model".to_string());

        publisher.push_chunk("Hello ");
        publisher.push_chunk("world");

        let mut sub = subscribe(session).expect("active generation");
        assert_eq!(sub.snapshot, "Hello world");
        assert!(sub.terminal_frame.is_none());

        publisher.push_chunk("!");
        publisher.push_terminal("TERM");

        assert_eq!(sub.rx.try_recv().unwrap(), "!");
        assert_eq!(sub.rx.try_recv().unwrap(), "TERM");

        // A late subscriber sees the terminal frame immediately in its snapshot.
        let late = subscribe(session).expect("still registered until finish");
        assert_eq!(late.snapshot, "Hello world!");
        assert_eq!(late.terminal_frame.as_deref(), Some("TERM"));

        finish(session, gen_id);
        assert!(subscribe(session).is_none());
    }
}
