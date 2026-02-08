//! Expiration Manager
//! 
//! Implements both lazy and active key expiration strategies.
//! - Lazy expiration: Keys are checked when accessed
//! - Active expiration: Background task periodically scans and removes expired keys

use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::interval;

use super::Store;

/// Configuration for the expiry manager
#[derive(Debug, Clone)]
pub struct ExpiryConfig {
    /// How often to run active expiration (default: 100ms)
    pub active_expiry_interval: Duration,
    /// Number of keys to sample per cycle
    pub sample_size: usize,
    /// Maximum percentage of expired keys to trigger aggressive cleanup
    pub aggressive_threshold: f64,
    /// Maximum keys to delete per cycle
    pub max_deletions_per_cycle: usize,
}

impl Default for ExpiryConfig {
    fn default() -> Self {
        Self {
            active_expiry_interval: Duration::from_millis(100),
            sample_size: 20,
            aggressive_threshold: 0.25, // 25%
            max_deletions_per_cycle: 100,
        }
    }
}

/// Manages key expiration
pub struct ExpiryManager {
    config: ExpiryConfig,
    store: Arc<Store>,
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl ExpiryManager {
    /// Create a new expiry manager
    pub fn new(store: Arc<Store>, config: ExpiryConfig) -> Self {
        Self {
            config,
            store,
            shutdown_tx: None,
        }
    }

    /// Start the background expiration task
    pub fn start(&mut self) -> mpsc::Sender<()> {
        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
        let store = Arc::clone(&self.store);
        let config = self.config.clone();
        
        tokio::spawn(async move {
            let mut interval = interval(config.active_expiry_interval);
            
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        Self::run_expiry_cycle(&store, &config);
                    }
                    _ = shutdown_rx.recv() => {
                        tracing::info!("Expiry manager shutting down");
                        break;
                    }
                }
            }
        });

        self.shutdown_tx = Some(shutdown_tx.clone());
        shutdown_tx
    }

    /// Run a single expiration cycle
    fn run_expiry_cycle(store: &Store, config: &ExpiryConfig) {
        let mut total_sampled = 0;
        let mut total_expired = 0;
        let mut deletions = 0;

        // Keep running until we either:
        // 1. Find fewer than threshold% expired keys
        // 2. Hit the max deletions limit
        loop {
            let expired_keys = store.sample_expired_keys(config.sample_size);
            total_sampled += config.sample_size;
            total_expired += expired_keys.len();

            if !expired_keys.is_empty() {
                deletions += expired_keys.len();
                store.purge_expired(&expired_keys);
            }

            // Check if we should continue
            if expired_keys.len() < config.sample_size {
                break; // Not enough expired keys found
            }

            let expired_ratio = expired_keys.len() as f64 / config.sample_size as f64;
            if expired_ratio < config.aggressive_threshold {
                break; // Below threshold
            }

            if deletions >= config.max_deletions_per_cycle {
                break; // Hit deletion limit
            }
        }

        if deletions > 0 {
            tracing::debug!(
                "Active expiry cycle: sampled={}, expired={}, deleted={}",
                total_sampled,
                total_expired,
                deletions
            );
        }
    }

    /// Stop the background task
    pub async fn stop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;

    #[tokio::test]
    async fn test_lazy_expiration() {
        let store = Arc::new(Store::new());
        
        // Set a key with short TTL
        store.set_string(Bytes::from("key"), "value", Some(Duration::from_millis(10)));
        
        // Should exist immediately
        assert!(store.exists(&Bytes::from("key")));
        
        // Wait for expiration
        tokio::time::sleep(Duration::from_millis(20)).await;
        
        // Should be expired (lazy deletion on access)
        assert!(!store.exists(&Bytes::from("key")));
    }

    #[tokio::test]
    async fn test_active_expiration() {
        let store = Arc::new(Store::new());
        let config = ExpiryConfig {
            active_expiry_interval: Duration::from_millis(10),
            sample_size: 10,
            aggressive_threshold: 0.25,
            max_deletions_per_cycle: 100,
        };
        
        let mut manager = ExpiryManager::new(Arc::clone(&store), config);
        let _shutdown = manager.start();
        
        // Set multiple keys with short TTL
        for i in 0..10 {
            store.set_string(
                Bytes::from(format!("key{}", i)),
                "value",
                Some(Duration::from_millis(5)),
            );
        }
        
        // Wait for expiration and active cleanup
        tokio::time::sleep(Duration::from_millis(50)).await;
        
        // All keys should be expired
        for i in 0..10 {
            assert!(!store.exists(&Bytes::from(format!("key{}", i))));
        }
    }
}
