use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static LIMIT_BYTES_PER_SEC: AtomicU64 = AtomicU64::new(0);
static NEXT_ALLOWED_AT: OnceLock<Mutex<Instant>> = OnceLock::new();

pub fn set_limit_kbps(kbps: u32) {
    LIMIT_BYTES_PER_SEC.store(u64::from(kbps) * 1024, Ordering::Relaxed);
}

pub async fn consume(bytes: usize) {
    let limit = LIMIT_BYTES_PER_SEC.load(Ordering::Relaxed);
    if limit == 0 || bytes == 0 {
        return;
    }

    let step = Duration::from_secs_f64(bytes as f64 / limit as f64);
    let sleep_for = {
        let now = Instant::now();
        let mutex = NEXT_ALLOWED_AT.get_or_init(|| Mutex::new(now));
        let Ok(mut next) = mutex.lock() else {
            return;
        };
        let scheduled = if *next > now { *next } else { now };
        *next = scheduled + step;
        scheduled.saturating_duration_since(now)
    };

    if !sleep_for.is_zero() {
        tokio::time::sleep(sleep_for).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unlimited_is_instant_and_limited_paces() {
        set_limit_kbps(0);
        let start = Instant::now();
        consume(1024 * 1024).await;
        assert!(start.elapsed() < Duration::from_millis(50));

        set_limit_kbps(100);
        let start = Instant::now();
        consume(10 * 1024).await;
        consume(10 * 1024).await;
        let elapsed = start.elapsed();
        set_limit_kbps(0);
        assert!(elapsed >= Duration::from_millis(80));
    }
}
