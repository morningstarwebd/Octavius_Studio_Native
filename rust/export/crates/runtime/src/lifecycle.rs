use parking_lot::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct LifecycleManager {
    last_activity: Mutex<Instant>,
    idle_timeout: Duration,
    shutdown_flag: AtomicU64,
}

impl LifecycleManager {
    pub fn new(idle_timeout_secs: u64) -> Self {
        Self {
            last_activity: Mutex::new(Instant::now()),
            idle_timeout: Duration::from_secs(idle_timeout_secs),
            shutdown_flag: AtomicU64::new(0),
        }
    }

    pub fn record_activity(&self) {
        *self.last_activity.lock() = Instant::now();
    }

    pub fn should_shutdown(&self) -> bool {
        self.last_activity.lock().elapsed() > self.idle_timeout
    }

    pub fn request_shutdown(&self) {
        self.shutdown_flag.store(1, Ordering::SeqCst);
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutdown_flag.load(Ordering::SeqCst) == 1
    }

    pub async fn run_idle_checker(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;

            if self.should_shutdown() {
                tracing::info!("Idle timeout reached, shutting down");
                self.request_shutdown();
                // Clean up registration file before exiting
                crate::registration::remove_service_json();
                std::process::exit(0);
            }
        }
    }
}
