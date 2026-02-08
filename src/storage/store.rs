//! Key-Value Store
//! 
//! Thread-safe storage layer with sharded locking for high concurrency.
//! Uses parking_lot for efficient synchronization.

use bytes::Bytes;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Entry, RedisValue, StringValue, ListValue, SetValue, HashValue, SortedSetValue};

/// Number of shards for concurrent access
const NUM_SHARDS: usize = 256;

/// A single shard of the key-value store
struct Shard {
    data: HashMap<Bytes, Entry>,
}

impl Shard {
    fn new() -> Self {
        Self {
            data: HashMap::new(),
        }
    }
}

/// The main key-value store
pub struct Store {
    shards: Vec<RwLock<Shard>>,
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    /// Create a new store
    pub fn new() -> Self {
        let shards = (0..NUM_SHARDS)
            .map(|_| RwLock::new(Shard::new()))
            .collect();
        
        Self { shards }
    }

    /// Get the shard index for a key
    fn shard_index(&self, key: &[u8]) -> usize {
        let hash = key.iter().fold(0u64, |acc, &b| {
            acc.wrapping_mul(31).wrapping_add(b as u64)
        });
        (hash as usize) % NUM_SHARDS
    }

    /// Get a value by key (with lazy expiration)
    pub fn get(&self, key: &Bytes) -> Option<RedisValue> {
        let idx = self.shard_index(key);
        let shard = self.shards[idx].read();
        
        if let Some(entry) = shard.data.get(key) {
            if entry.is_expired() {
                drop(shard);
                // Lazy deletion - remove expired key
                let mut shard = self.shards[idx].write();
                shard.data.remove(key);
                return None;
            }
            Some(entry.value.clone())
        } else {
            None
        }
    }

    /// Get an entry by key (includes TTL info)
    pub fn get_entry(&self, key: &Bytes) -> Option<Entry> {
        let idx = self.shard_index(key);
        let shard = self.shards[idx].read();
        
        if let Some(entry) = shard.data.get(key) {
            if entry.is_expired() {
                drop(shard);
                let mut shard = self.shards[idx].write();
                shard.data.remove(key);
                return None;
            }
            Some(entry.clone())
        } else {
            None
        }
    }

    /// Set a value with optional expiration
    pub fn set(&self, key: Bytes, value: RedisValue, ttl: Option<Duration>) {
        let idx = self.shard_index(&key);
        let mut shard = self.shards[idx].write();
        
        let entry = if let Some(ttl) = ttl {
            Entry::with_expiry(value, ttl)
        } else {
            Entry::new(value)
        };
        
        shard.data.insert(key, entry);
    }

    /// Set a string value
    pub fn set_string(&self, key: Bytes, value: impl Into<Bytes>, ttl: Option<Duration>) {
        let string_value = StringValue::new(value.into());
        self.set(key, RedisValue::String(string_value), ttl);
    }

    /// Delete a key
    pub fn del(&self, key: &Bytes) -> bool {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        shard.data.remove(key).is_some()
    }

    /// Delete multiple keys
    pub fn del_multi(&self, keys: &[Bytes]) -> usize {
        keys.iter().filter(|k| self.del(k)).count()
    }

    /// Check if key exists
    pub fn exists(&self, key: &Bytes) -> bool {
        let idx = self.shard_index(key);
        let shard = self.shards[idx].read();
        
        if let Some(entry) = shard.data.get(key) {
            if entry.is_expired() {
                drop(shard);
                let mut shard = self.shards[idx].write();
                shard.data.remove(key);
                return false;
            }
            true
        } else {
            false
        }
    }

    /// Get the type of a key
    pub fn key_type(&self, key: &Bytes) -> Option<&'static str> {
        self.get(key).map(|v| v.type_name())
    }

    /// Set expiration on a key
    pub fn expire(&self, key: &Bytes, ttl: Duration) -> bool {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        if let Some(entry) = shard.data.get_mut(key) {
            if entry.is_expired() {
                shard.data.remove(key);
                return false;
            }
            entry.set_expiry(ttl);
            true
        } else {
            false
        }
    }

    /// Set expiration at a specific time
    pub fn expire_at(&self, key: &Bytes, time: Instant) -> bool {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        if let Some(entry) = shard.data.get_mut(key) {
            if entry.is_expired() {
                shard.data.remove(key);
                return false;
            }
            entry.expires_at = Some(time);
            true
        } else {
            false
        }
    }

    /// Remove expiration
    pub fn persist(&self, key: &Bytes) -> bool {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        if let Some(entry) = shard.data.get_mut(key) {
            if entry.expires_at.is_some() {
                entry.persist();
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    /// Get TTL in seconds (-1 if no expiry, -2 if not exists)
    pub fn ttl(&self, key: &Bytes) -> i64 {
        let idx = self.shard_index(key);
        let shard = self.shards[idx].read();
        
        if let Some(entry) = shard.data.get(key) {
            if entry.is_expired() {
                return -2;
            }
            entry.ttl_ms().map(|ms| ms / 1000).unwrap_or(-1)
        } else {
            -2
        }
    }

    /// Get TTL in milliseconds
    pub fn pttl(&self, key: &Bytes) -> i64 {
        let idx = self.shard_index(key);
        let shard = self.shards[idx].read();
        
        if let Some(entry) = shard.data.get(key) {
            if entry.is_expired() {
                return -2;
            }
            entry.ttl_ms().unwrap_or(-1)
        } else {
            -2
        }
    }

    /// Rename a key
    pub fn rename(&self, old_key: &Bytes, new_key: Bytes) -> bool {
        // Get the value first
        let entry = {
            let idx = self.shard_index(old_key);
            let mut shard = self.shards[idx].write();
            shard.data.remove(old_key)
        };
        
        if let Some(entry) = entry {
            if entry.is_expired() {
                return false;
            }
            let idx = self.shard_index(&new_key);
            let mut shard = self.shards[idx].write();
            shard.data.insert(new_key, entry);
            true
        } else {
            false
        }
    }

    /// Increment a string value
    pub fn incr(&self, key: &Bytes, delta: i64) -> Result<i64, &'static str> {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        match shard.data.get_mut(key) {
            Some(entry) => {
                if entry.is_expired() {
                    // Create new with value delta
                    let value = StringValue::new(delta.to_string().into_bytes());
                    *entry = Entry::new(RedisValue::String(value));
                    return Ok(delta);
                }
                
                if let Some(string) = entry.value.as_string_mut() {
                    string.incr(delta)
                } else {
                    Err("WRONGTYPE Operation against a key holding the wrong kind of value")
                }
            }
            None => {
                // Create new
                let value = StringValue::new(delta.to_string().into_bytes());
                shard.data.insert(key.clone(), Entry::new(RedisValue::String(value)));
                Ok(delta)
            }
        }
    }

    /// Execute an operation on a list, creating if needed
    pub fn with_list<F, R>(&self, key: &Bytes, create: bool, f: F) -> Result<R, &'static str>
    where
        F: FnOnce(&mut ListValue) -> R,
    {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        match shard.data.get_mut(key) {
            Some(entry) => {
                if entry.is_expired() {
                    if create {
                        let mut list = ListValue::new();
                        let result = f(&mut list);
                        *entry = Entry::new(RedisValue::List(list));
                        Ok(result)
                    } else {
                        shard.data.remove(key);
                        Err("Key does not exist")
                    }
                } else if let Some(list) = entry.value.as_list_mut() {
                    Ok(f(list))
                } else {
                    Err("WRONGTYPE Operation against a key holding the wrong kind of value")
                }
            }
            None => {
                if create {
                    let mut list = ListValue::new();
                    let result = f(&mut list);
                    shard.data.insert(key.clone(), Entry::new(RedisValue::List(list)));
                    Ok(result)
                } else {
                    Err("Key does not exist")
                }
            }
        }
    }

    /// Execute an operation on a set, creating if needed
    pub fn with_set<F, R>(&self, key: &Bytes, create: bool, f: F) -> Result<R, &'static str>
    where
        F: FnOnce(&mut SetValue) -> R,
    {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        match shard.data.get_mut(key) {
            Some(entry) => {
                if entry.is_expired() {
                    if create {
                        let mut set = SetValue::new();
                        let result = f(&mut set);
                        *entry = Entry::new(RedisValue::Set(set));
                        Ok(result)
                    } else {
                        shard.data.remove(key);
                        Err("Key does not exist")
                    }
                } else if let Some(set) = entry.value.as_set_mut() {
                    Ok(f(set))
                } else {
                    Err("WRONGTYPE Operation against a key holding the wrong kind of value")
                }
            }
            None => {
                if create {
                    let mut set = SetValue::new();
                    let result = f(&mut set);
                    shard.data.insert(key.clone(), Entry::new(RedisValue::Set(set)));
                    Ok(result)
                } else {
                    Err("Key does not exist")
                }
            }
        }
    }

    /// Execute a read operation on a set
    pub fn with_set_read<F, R>(&self, key: &Bytes, f: F) -> Result<R, &'static str>
    where
        F: FnOnce(&SetValue) -> R,
    {
        let idx = self.shard_index(key);
        let shard = self.shards[idx].read();
        
        match shard.data.get(key) {
            Some(entry) => {
                if entry.is_expired() {
                    Err("Key does not exist")
                } else if let Some(set) = entry.value.as_set() {
                    Ok(f(set))
                } else {
                    Err("WRONGTYPE Operation against a key holding the wrong kind of value")
                }
            }
            None => Err("Key does not exist"),
        }
    }

    /// Execute an operation on a hash, creating if needed
    pub fn with_hash<F, R>(&self, key: &Bytes, create: bool, f: F) -> Result<R, &'static str>
    where
        F: FnOnce(&mut HashValue) -> R,
    {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        match shard.data.get_mut(key) {
            Some(entry) => {
                if entry.is_expired() {
                    if create {
                        let mut hash = HashValue::new();
                        let result = f(&mut hash);
                        *entry = Entry::new(RedisValue::Hash(hash));
                        Ok(result)
                    } else {
                        shard.data.remove(key);
                        Err("Key does not exist")
                    }
                } else if let Some(hash) = entry.value.as_hash_mut() {
                    Ok(f(hash))
                } else {
                    Err("WRONGTYPE Operation against a key holding the wrong kind of value")
                }
            }
            None => {
                if create {
                    let mut hash = HashValue::new();
                    let result = f(&mut hash);
                    shard.data.insert(key.clone(), Entry::new(RedisValue::Hash(hash)));
                    Ok(result)
                } else {
                    Err("Key does not exist")
                }
            }
        }
    }

    /// Execute an operation on a sorted set, creating if needed
    pub fn with_sorted_set<F, R>(&self, key: &Bytes, create: bool, f: F) -> Result<R, &'static str>
    where
        F: FnOnce(&mut SortedSetValue) -> R,
    {
        let idx = self.shard_index(key);
        let mut shard = self.shards[idx].write();
        
        match shard.data.get_mut(key) {
            Some(entry) => {
                if entry.is_expired() {
                    if create {
                        let mut zset = SortedSetValue::new();
                        let result = f(&mut zset);
                        *entry = Entry::new(RedisValue::SortedSet(zset));
                        Ok(result)
                    } else {
                        shard.data.remove(key);
                        Err("Key does not exist")
                    }
                } else if let Some(zset) = entry.value.as_sorted_set_mut() {
                    Ok(f(zset))
                } else {
                    Err("WRONGTYPE Operation against a key holding the wrong kind of value")
                }
            }
            None => {
                if create {
                    let mut zset = SortedSetValue::new();
                    let result = f(&mut zset);
                    shard.data.insert(key.clone(), Entry::new(RedisValue::SortedSet(zset)));
                    Ok(result)
                } else {
                    Err("Key does not exist")
                }
            }
        }
    }

    /// Get all keys matching a pattern (KEYS command)
    pub fn keys(&self, pattern: &str) -> Vec<Bytes> {
        let mut result = Vec::new();
        let pattern = GlobPattern::new(pattern);
        
        for shard in &self.shards {
            let shard = shard.read();
            for (key, entry) in &shard.data {
                if !entry.is_expired() {
                    if let Ok(key_str) = std::str::from_utf8(key) {
                        if pattern.matches(key_str) {
                            result.push(key.clone());
                        }
                    }
                }
            }
        }
        
        result
    }

    /// Get database size (number of keys)
    pub fn dbsize(&self) -> usize {
        self.shards.iter().map(|s| s.read().data.len()).sum()
    }

    /// Flush all data
    pub fn flushdb(&self) {
        for shard in &self.shards {
            let mut shard = shard.write();
            shard.data.clear();
        }
    }

    /// Get expired keys for active expiration
    pub fn sample_expired_keys(&self, count: usize) -> Vec<Bytes> {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let mut expired = Vec::new();
        
        for _ in 0..count {
            let shard_idx = rng.gen_range(0..NUM_SHARDS);
            let shard = self.shards[shard_idx].read();
            
            if let Some((key, entry)) = shard.data.iter().next() {
                if entry.is_expired() {
                    expired.push(key.clone());
                }
            }
        }
        
        expired
    }

    /// Remove expired keys (active expiration)
    pub fn purge_expired(&self, keys: &[Bytes]) {
        for key in keys {
            let idx = self.shard_index(key);
            let mut shard = self.shards[idx].write();
            
            if let Some(entry) = shard.data.get(key) {
                if entry.is_expired() {
                    shard.data.remove(key);
                }
            }
        }
    }

    /// Get all data for persistence (RDB snapshot)
    pub fn snapshot(&self) -> Vec<(Bytes, Entry)> {
        let mut result = Vec::new();
        
        for shard in &self.shards {
            let shard = shard.read();
            for (key, entry) in &shard.data {
                if !entry.is_expired() {
                    result.push((key.clone(), entry.clone()));
                }
            }
        }
        
        result
    }

    /// Restore from snapshot
    pub fn restore(&self, data: Vec<(Bytes, Entry)>) {
        // Clear existing data
        self.flushdb();
        
        // Restore
        for (key, entry) in data {
            let idx = self.shard_index(&key);
            let mut shard = self.shards[idx].write();
            shard.data.insert(key, entry);
        }
    }
}

/// Simple glob pattern matcher
struct GlobPattern {
    pattern: String,
}

impl GlobPattern {
    fn new(pattern: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
        }
    }

    fn matches(&self, s: &str) -> bool {
        self.matches_impl(&self.pattern, s)
    }

    fn matches_impl(&self, pattern: &str, s: &str) -> bool {
        let mut p = pattern.chars().peekable();
        let mut s = s.chars().peekable();

        while let Some(pc) = p.next() {
            match pc {
                '*' => {
                    // Skip consecutive *
                    while p.peek() == Some(&'*') {
                        p.next();
                    }
                    
                    // * at end matches everything
                    if p.peek().is_none() {
                        return true;
                    }
                    
                    // Try matching rest of pattern at each position
                    let rest_pattern: String = p.collect();
                    let mut rest_s: String = s.collect();
                    
                    while !rest_s.is_empty() {
                        if self.matches_impl(&rest_pattern, &rest_s) {
                            return true;
                        }
                        rest_s.remove(0);
                    }
                    
                    return self.matches_impl(&rest_pattern, "");
                }
                '?' => {
                    if s.next().is_none() {
                        return false;
                    }
                }
                '[' => {
                    let mut negated = false;
                    let mut matched = false;
                    
                    if p.peek() == Some(&'^') || p.peek() == Some(&'!') {
                        negated = true;
                        p.next();
                    }
                    
                    let sc = match s.next() {
                        Some(c) => c,
                        None => return false,
                    };
                    
                    while let Some(pc) = p.next() {
                        if pc == ']' {
                            break;
                        }
                        
                        if p.peek() == Some(&'-') {
                            p.next(); // consume -
                            if let Some(end) = p.next() {
                                if sc >= pc && sc <= end {
                                    matched = true;
                                }
                            }
                        } else if pc == sc {
                            matched = true;
                        }
                    }
                    
                    if negated == matched {
                        return false;
                    }
                }
                '\\' => {
                    // Escape next character
                    if let Some(escaped) = p.next() {
                        if s.next() != Some(escaped) {
                            return false;
                        }
                    }
                }
                c => {
                    if s.next() != Some(c) {
                        return false;
                    }
                }
            }
        }

        s.next().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_operations() {
        let store = Store::new();
        
        store.set_string(Bytes::from("key1"), "value1", None);
        
        if let Some(RedisValue::String(s)) = store.get(&Bytes::from("key1")) {
            assert_eq!(s.as_str(), Some("value1"));
        } else {
            panic!("Expected string value");
        }
        
        assert!(store.exists(&Bytes::from("key1")));
        assert!(!store.exists(&Bytes::from("key2")));
    }

    #[test]
    fn test_expiration() {
        let store = Store::new();
        
        store.set_string(Bytes::from("key"), "value", Some(Duration::from_millis(1)));
        
        assert!(store.exists(&Bytes::from("key")));
        
        std::thread::sleep(Duration::from_millis(10));
        
        assert!(!store.exists(&Bytes::from("key")));
    }

    #[test]
    fn test_incr() {
        let store = Store::new();
        
        assert_eq!(store.incr(&Bytes::from("counter"), 1).unwrap(), 1);
        assert_eq!(store.incr(&Bytes::from("counter"), 5).unwrap(), 6);
        assert_eq!(store.incr(&Bytes::from("counter"), -2).unwrap(), 4);
    }

    #[test]
    fn test_glob_pattern() {
        let pattern = GlobPattern::new("hello*");
        assert!(pattern.matches("hello"));
        assert!(pattern.matches("helloworld"));
        assert!(!pattern.matches("world"));
        
        let pattern = GlobPattern::new("h?llo");
        assert!(pattern.matches("hello"));
        assert!(pattern.matches("hallo"));
        assert!(!pattern.matches("hllo"));
        
        let pattern = GlobPattern::new("h[ae]llo");
        assert!(pattern.matches("hello"));
        assert!(pattern.matches("hallo"));
        assert!(!pattern.matches("hillo"));
    }
}
