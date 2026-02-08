//! Storage layer for Redis data structures
//! 
//! This module implements all Redis data types with proper concurrency support
//! using fine-grained locking for high performance.

mod value;
mod skiplist;
mod store;
mod expiry;

pub use value::{RedisValue, StringValue, ListValue, SetValue, HashValue, SortedSetValue};
pub use skiplist::SkipList;
pub use store::Store;
pub use expiry::ExpiryManager;

use std::time::{Duration, Instant};

/// Entry in the store with optional expiration
#[derive(Debug, Clone)]
pub struct Entry {
    /// The actual value
    pub value: RedisValue,
    /// Expiration time (None = never expires)
    pub expires_at: Option<Instant>,
}

impl Entry {
    /// Create a new entry without expiration
    pub fn new(value: RedisValue) -> Self {
        Self {
            value,
            expires_at: None,
        }
    }

    /// Create a new entry with expiration
    pub fn with_expiry(value: RedisValue, ttl: Duration) -> Self {
        Self {
            value,
            expires_at: Some(Instant::now() + ttl),
        }
    }

    /// Check if the entry has expired
    pub fn is_expired(&self) -> bool {
        self.expires_at.map(|t| Instant::now() >= t).unwrap_or(false)
    }

    /// Get remaining TTL in milliseconds
    pub fn ttl_ms(&self) -> Option<i64> {
        self.expires_at.map(|t| {
            let now = Instant::now();
            if now >= t {
                -2 // Expired
            } else {
                (t - now).as_millis() as i64
            }
        })
    }

    /// Set expiration
    pub fn set_expiry(&mut self, ttl: Duration) {
        self.expires_at = Some(Instant::now() + ttl);
    }

    /// Remove expiration
    pub fn persist(&mut self) {
        self.expires_at = None;
    }
}
