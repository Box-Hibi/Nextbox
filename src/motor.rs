//! Session diagnostics. No track names, IDs, URLs or credentials.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
static GAPS: AtomicUsize = AtomicUsize::new(0);
static RECONNECTS: AtomicUsize = AtomicUsize::new(0);
static FAILURES: AtomicUsize = AtomicUsize::new(0);
static NATIVE: AtomicUsize = AtomicUsize::new(0);
static STARTS: AtomicUsize = AtomicUsize::new(0);
static LAST_MS: AtomicUsize = AtomicUsize::new(0);

pub fn gap() { GAPS.fetch_add(1, Relaxed); }
pub fn reconnect() { RECONNECTS.fetch_add(1, Relaxed); }
pub fn failure() { FAILURES.fetch_add(1, Relaxed); }
pub fn direct() { NATIVE.fetch_add(1, Relaxed); }
pub fn started(at: Instant) {
    LAST_MS.store(at.elapsed().as_millis() as usize, Relaxed);
    STARTS.fetch_add(1, Relaxed);
    crate::audio_cache::log("orden_a_salida", at, "ok");
}
pub fn report() -> String {
    let last = if STARTS.load(Relaxed) == 0 {
        "sin datos".to_owned()
    } else {
        format!("{} ms", LAST_MS.load(Relaxed))
    };
    format!("Nextbox {} · Motor 2\nÚltimo inicio en línea hasta la salida de audio · {}\nInicios · {}    Cortes de búfer · {}    Reconexiones · {}\nFallos de carga · {}    Enlaces directos en Rust · {}",
        env!("CARGO_PKG_VERSION"), last, STARTS.load(Relaxed), GAPS.load(Relaxed),
        RECONNECTS.load(Relaxed), FAILURES.load(Relaxed), NATIVE.load(Relaxed))
}
