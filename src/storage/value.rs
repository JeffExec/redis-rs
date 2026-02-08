//! Redis value types
//! 
//! Implements all Redis data structures: Strings, Lists, Sets, Hashes, and Sorted Sets.

use bytes::Bytes;
use std::collections::{HashMap, HashSet, VecDeque};
use super::SkipList;

/// All possible Redis value types
#[derive(Debug, Clone)]
pub enum RedisValue {
    String(StringValue),
    List(ListValue),
    Set(SetValue),
    Hash(HashValue),
    SortedSet(SortedSetValue),
}

impl RedisValue {
    /// Get the type name
    pub fn type_name(&self) -> &'static str {
        match self {
            RedisValue::String(_) => "string",
            RedisValue::List(_) => "list",
            RedisValue::Set(_) => "set",
            RedisValue::Hash(_) => "hash",
            RedisValue::SortedSet(_) => "zset",
        }
    }

    /// Try to get as string
    pub fn as_string(&self) -> Option<&StringValue> {
        match self {
            RedisValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// Try to get as mutable string
    pub fn as_string_mut(&mut self) -> Option<&mut StringValue> {
        match self {
            RedisValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// Try to get as list
    pub fn as_list(&self) -> Option<&ListValue> {
        match self {
            RedisValue::List(l) => Some(l),
            _ => None,
        }
    }

    /// Try to get as mutable list
    pub fn as_list_mut(&mut self) -> Option<&mut ListValue> {
        match self {
            RedisValue::List(l) => Some(l),
            _ => None,
        }
    }

    /// Try to get as set
    pub fn as_set(&self) -> Option<&SetValue> {
        match self {
            RedisValue::Set(s) => Some(s),
            _ => None,
        }
    }

    /// Try to get as mutable set
    pub fn as_set_mut(&mut self) -> Option<&mut SetValue> {
        match self {
            RedisValue::Set(s) => Some(s),
            _ => None,
        }
    }

    /// Try to get as hash
    pub fn as_hash(&self) -> Option<&HashValue> {
        match self {
            RedisValue::Hash(h) => Some(h),
            _ => None,
        }
    }

    /// Try to get as mutable hash
    pub fn as_hash_mut(&mut self) -> Option<&mut HashValue> {
        match self {
            RedisValue::Hash(h) => Some(h),
            _ => None,
        }
    }

    /// Try to get as sorted set
    pub fn as_sorted_set(&self) -> Option<&SortedSetValue> {
        match self {
            RedisValue::SortedSet(z) => Some(z),
            _ => None,
        }
    }

    /// Try to get as mutable sorted set
    pub fn as_sorted_set_mut(&mut self) -> Option<&mut SortedSetValue> {
        match self {
            RedisValue::SortedSet(z) => Some(z),
            _ => None,
        }
    }
}

/// String value type
#[derive(Debug, Clone)]
pub struct StringValue {
    data: Bytes,
}

impl StringValue {
    /// Create a new string value
    pub fn new(data: impl Into<Bytes>) -> Self {
        Self { data: data.into() }
    }

    /// Get the raw bytes
    pub fn as_bytes(&self) -> &Bytes {
        &self.data
    }

    /// Get as string if valid UTF-8
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.data).ok()
    }

    /// Get length
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Set new value
    pub fn set(&mut self, data: impl Into<Bytes>) {
        self.data = data.into();
    }

    /// Append to the value
    pub fn append(&mut self, data: &[u8]) -> usize {
        let mut new_data = self.data.to_vec();
        new_data.extend_from_slice(data);
        let len = new_data.len();
        self.data = Bytes::from(new_data);
        len
    }

    /// Try to parse as integer
    pub fn as_i64(&self) -> Option<i64> {
        self.as_str()?.parse().ok()
    }

    /// Increment as integer
    pub fn incr(&mut self, delta: i64) -> Result<i64, &'static str> {
        let current = self.as_i64().ok_or("value is not an integer")?;
        let new_value = current.checked_add(delta).ok_or("integer overflow")?;
        self.data = Bytes::from(new_value.to_string());
        Ok(new_value)
    }

    /// Increment as float
    pub fn incr_float(&mut self, delta: f64) -> Result<f64, &'static str> {
        let current: f64 = self.as_str()
            .ok_or("value is not a valid float")?
            .parse()
            .map_err(|_| "value is not a valid float")?;
        let new_value = current + delta;
        if new_value.is_nan() || new_value.is_infinite() {
            return Err("increment would produce NaN or infinity");
        }
        self.data = Bytes::from(format!("{}", new_value));
        Ok(new_value)
    }

    /// Get a range of bytes
    pub fn getrange(&self, start: i64, end: i64) -> Bytes {
        let len = self.data.len() as i64;
        
        // Normalize negative indices
        let start = if start < 0 { (len + start).max(0) } else { start.min(len) } as usize;
        let end = if end < 0 { (len + end).max(-1) } else { end.min(len - 1) } as usize;
        
        if start > end || start >= self.data.len() {
            return Bytes::new();
        }
        
        self.data.slice(start..=end.min(self.data.len() - 1))
    }

    /// Set a range of bytes
    pub fn setrange(&mut self, offset: usize, data: &[u8]) -> usize {
        let mut buf = self.data.to_vec();
        
        // Extend with zeros if needed
        if offset > buf.len() {
            buf.resize(offset, 0);
        }
        
        // Replace or extend
        for (i, &byte) in data.iter().enumerate() {
            if offset + i < buf.len() {
                buf[offset + i] = byte;
            } else {
                buf.push(byte);
            }
        }
        
        let len = buf.len();
        self.data = Bytes::from(buf);
        len
    }
}

impl From<&str> for StringValue {
    fn from(s: &str) -> Self {
        Self::new(s.as_bytes().to_vec())
    }
}

impl From<String> for StringValue {
    fn from(s: String) -> Self {
        Self::new(s.into_bytes())
    }
}

impl From<Vec<u8>> for StringValue {
    fn from(v: Vec<u8>) -> Self {
        Self::new(v)
    }
}

/// List value type (doubly-linked list behavior with VecDeque)
#[derive(Debug, Clone)]
pub struct ListValue {
    data: VecDeque<Bytes>,
}

impl Default for ListValue {
    fn default() -> Self {
        Self::new()
    }
}

impl ListValue {
    /// Create a new empty list
    pub fn new() -> Self {
        Self {
            data: VecDeque::new(),
        }
    }

    /// Get length
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Push to the left (head)
    pub fn lpush(&mut self, values: impl IntoIterator<Item = Bytes>) -> usize {
        for value in values {
            self.data.push_front(value);
        }
        self.data.len()
    }

    /// Push to the right (tail)
    pub fn rpush(&mut self, values: impl IntoIterator<Item = Bytes>) -> usize {
        for value in values {
            self.data.push_back(value);
        }
        self.data.len()
    }

    /// Pop from the left (head)
    pub fn lpop(&mut self, count: usize) -> Vec<Bytes> {
        let count = count.min(self.data.len());
        (0..count).filter_map(|_| self.data.pop_front()).collect()
    }

    /// Pop from the right (tail)
    pub fn rpop(&mut self, count: usize) -> Vec<Bytes> {
        let count = count.min(self.data.len());
        (0..count).filter_map(|_| self.data.pop_back()).collect()
    }

    /// Get a range of elements
    pub fn lrange(&self, start: i64, stop: i64) -> Vec<Bytes> {
        let len = self.data.len() as i64;
        
        // Normalize negative indices
        let start = if start < 0 { (len + start).max(0) } else { start } as usize;
        let stop = if stop < 0 { len + stop } else { stop } as usize;
        
        if start > stop || start >= self.data.len() {
            return Vec::new();
        }
        
        let stop = stop.min(self.data.len() - 1);
        self.data.iter().skip(start).take(stop - start + 1).cloned().collect()
    }

    /// Get element at index
    pub fn lindex(&self, index: i64) -> Option<&Bytes> {
        let len = self.data.len() as i64;
        let idx = if index < 0 { len + index } else { index };
        
        if idx < 0 || idx >= len {
            return None;
        }
        
        self.data.get(idx as usize)
    }

    /// Set element at index
    pub fn lset(&mut self, index: i64, value: Bytes) -> bool {
        let len = self.data.len() as i64;
        let idx = if index < 0 { len + index } else { index };
        
        if idx < 0 || idx >= len {
            return false;
        }
        
        self.data[idx as usize] = value;
        true
    }

    /// Insert before/after pivot
    pub fn linsert(&mut self, before: bool, pivot: &[u8], value: Bytes) -> i64 {
        if let Some(pos) = self.data.iter().position(|v| v.as_ref() == pivot) {
            let insert_pos = if before { pos } else { pos + 1 };
            self.data.insert(insert_pos, value);
            self.data.len() as i64
        } else {
            -1
        }
    }

    /// Remove elements
    pub fn lrem(&mut self, count: i64, value: &[u8]) -> usize {
        let mut removed = 0;
        
        if count > 0 {
            // Remove from head
            let mut i = 0;
            while i < self.data.len() && removed < count as usize {
                if self.data[i].as_ref() == value {
                    self.data.remove(i);
                    removed += 1;
                } else {
                    i += 1;
                }
            }
        } else if count < 0 {
            // Remove from tail
            let count = (-count) as usize;
            let mut i = self.data.len();
            while i > 0 && removed < count {
                i -= 1;
                if self.data[i].as_ref() == value {
                    self.data.remove(i);
                    removed += 1;
                }
            }
        } else {
            // Remove all
            self.data.retain(|v| {
                if v.as_ref() == value {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
        }
        
        removed
    }

    /// Trim to range
    pub fn ltrim(&mut self, start: i64, stop: i64) {
        let len = self.data.len() as i64;
        
        let start = if start < 0 { (len + start).max(0) } else { start } as usize;
        let stop = if stop < 0 { len + stop } else { stop } as usize;
        
        if start > stop || start >= self.data.len() {
            self.data.clear();
            return;
        }
        
        let stop = stop.min(self.data.len() - 1);
        self.data = self.data.drain(start..=stop).collect();
    }
}

/// Set value type
#[derive(Debug, Clone)]
pub struct SetValue {
    data: HashSet<Bytes>,
}

impl Default for SetValue {
    fn default() -> Self {
        Self::new()
    }
}

impl SetValue {
    /// Create a new empty set
    pub fn new() -> Self {
        Self {
            data: HashSet::new(),
        }
    }

    /// Get size
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Add members
    pub fn sadd(&mut self, members: impl IntoIterator<Item = Bytes>) -> usize {
        let mut added = 0;
        for member in members {
            if self.data.insert(member) {
                added += 1;
            }
        }
        added
    }

    /// Remove members
    pub fn srem(&mut self, members: impl IntoIterator<Item = Bytes>) -> usize {
        let mut removed = 0;
        for member in members {
            if self.data.remove(&member) {
                removed += 1;
            }
        }
        removed
    }

    /// Check if member exists
    pub fn sismember(&self, member: &[u8]) -> bool {
        self.data.contains(member)
    }

    /// Get all members
    pub fn smembers(&self) -> Vec<Bytes> {
        self.data.iter().cloned().collect()
    }

    /// Get random members
    pub fn srandmember(&self, count: i64) -> Vec<Bytes> {
        use rand::seq::SliceRandom;
        let mut rng = rand::thread_rng();
        let members: Vec<_> = self.data.iter().cloned().collect();
        
        if count >= 0 {
            let count = count as usize;
            members.choose_multiple(&mut rng, count.min(members.len())).cloned().collect()
        } else {
            // Negative count: may return duplicates
            let count = (-count) as usize;
            (0..count)
                .filter_map(|_| members.choose(&mut rng).cloned())
                .collect()
        }
    }

    /// Pop random member
    pub fn spop(&mut self, count: usize) -> Vec<Bytes> {
        use rand::seq::SliceRandom;
        let mut rng = rand::thread_rng();
        
        let count = count.min(self.data.len());
        let members: Vec<_> = self.data.iter().cloned().collect();
        let to_remove: Vec<_> = members.choose_multiple(&mut rng, count).cloned().collect();
        
        for member in &to_remove {
            self.data.remove(member);
        }
        
        to_remove
    }

    /// Intersection with other sets
    pub fn sinter<'a>(sets: impl Iterator<Item = &'a SetValue>) -> Vec<Bytes> {
        let mut sets: Vec<_> = sets.collect();
        if sets.is_empty() {
            return Vec::new();
        }
        
        // Sort by size for efficiency
        sets.sort_by_key(|s| s.len());
        
        let first = sets.remove(0);
        first
            .data
            .iter()
            .filter(|m| sets.iter().all(|s| s.data.contains(*m)))
            .cloned()
            .collect()
    }

    /// Union with other sets
    pub fn sunion<'a>(sets: impl Iterator<Item = &'a SetValue>) -> Vec<Bytes> {
        let mut result = HashSet::new();
        for set in sets {
            result.extend(set.data.iter().cloned());
        }
        result.into_iter().collect()
    }

    /// Difference with other sets
    pub fn sdiff<'a>(first: &SetValue, others: impl Iterator<Item = &'a SetValue>) -> Vec<Bytes> {
        let others: Vec<_> = others.collect();
        first
            .data
            .iter()
            .filter(|m| !others.iter().any(|s| s.data.contains(*m)))
            .cloned()
            .collect()
    }

    /// Get internal data reference
    pub fn data(&self) -> &HashSet<Bytes> {
        &self.data
    }
}

/// Hash value type
#[derive(Debug, Clone)]
pub struct HashValue {
    data: HashMap<Bytes, Bytes>,
}

impl Default for HashValue {
    fn default() -> Self {
        Self::new()
    }
}

impl HashValue {
    /// Create a new empty hash
    pub fn new() -> Self {
        Self {
            data: HashMap::new(),
        }
    }

    /// Get size
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Set field
    pub fn hset(&mut self, field: Bytes, value: Bytes) -> bool {
        self.data.insert(field, value).is_none()
    }

    /// Set multiple fields
    pub fn hmset(&mut self, pairs: impl IntoIterator<Item = (Bytes, Bytes)>) -> usize {
        let mut count = 0;
        for (field, value) in pairs {
            if self.data.insert(field, value).is_none() {
                count += 1;
            }
        }
        count
    }

    /// Set field only if it doesn't exist
    pub fn hsetnx(&mut self, field: Bytes, value: Bytes) -> bool {
        if self.data.contains_key(&field) {
            false
        } else {
            self.data.insert(field, value);
            true
        }
    }

    /// Get field
    pub fn hget(&self, field: &[u8]) -> Option<&Bytes> {
        self.data.get(field)
    }

    /// Get multiple fields
    pub fn hmget(&self, fields: impl IntoIterator<Item = Bytes>) -> Vec<Option<Bytes>> {
        fields
            .into_iter()
            .map(|f| self.data.get(&f).cloned())
            .collect()
    }

    /// Delete fields
    pub fn hdel(&mut self, fields: impl IntoIterator<Item = Bytes>) -> usize {
        let mut deleted = 0;
        for field in fields {
            if self.data.remove(&field).is_some() {
                deleted += 1;
            }
        }
        deleted
    }

    /// Check if field exists
    pub fn hexists(&self, field: &[u8]) -> bool {
        self.data.contains_key(field)
    }

    /// Get all fields
    pub fn hkeys(&self) -> Vec<Bytes> {
        self.data.keys().cloned().collect()
    }

    /// Get all values
    pub fn hvals(&self) -> Vec<Bytes> {
        self.data.values().cloned().collect()
    }

    /// Get all field-value pairs
    pub fn hgetall(&self) -> Vec<(Bytes, Bytes)> {
        self.data.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// Increment integer field
    pub fn hincrby(&mut self, field: Bytes, delta: i64) -> Result<i64, &'static str> {
        let current = self
            .data
            .get(&field)
            .map(|v| std::str::from_utf8(v).ok()?.parse::<i64>().ok())
            .flatten()
            .unwrap_or(0);
        
        let new_value = current.checked_add(delta).ok_or("integer overflow")?;
        self.data.insert(field, Bytes::from(new_value.to_string()));
        Ok(new_value)
    }

    /// Increment float field
    pub fn hincrbyfloat(&mut self, field: Bytes, delta: f64) -> Result<f64, &'static str> {
        let current: f64 = self
            .data
            .get(&field)
            .map(|v| std::str::from_utf8(v).ok()?.parse().ok())
            .flatten()
            .unwrap_or(0.0);
        
        let new_value = current + delta;
        if new_value.is_nan() || new_value.is_infinite() {
            return Err("increment would produce NaN or infinity");
        }
        self.data.insert(field, Bytes::from(format!("{}", new_value)));
        Ok(new_value)
    }

    /// Get string length of field
    pub fn hstrlen(&self, field: &[u8]) -> usize {
        self.data.get(field).map(|v| v.len()).unwrap_or(0)
    }
}

/// Sorted set value type using skip list
#[derive(Debug, Clone)]
pub struct SortedSetValue {
    /// Skip list for score-ordered access
    skiplist: SkipList<f64, Bytes>,
    /// Hash map for O(1) member lookup
    members: HashMap<Bytes, f64>,
}

impl Default for SortedSetValue {
    fn default() -> Self {
        Self::new()
    }
}

impl SortedSetValue {
    /// Create a new empty sorted set
    pub fn new() -> Self {
        Self {
            skiplist: SkipList::new(),
            members: HashMap::new(),
        }
    }

    /// Get size
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Add members with scores
    pub fn zadd(&mut self, items: impl IntoIterator<Item = (f64, Bytes)>, nx: bool, xx: bool, gt: bool, lt: bool) -> usize {
        let mut added = 0;
        
        for (score, member) in items {
            let existing = self.members.get(&member).copied();
            
            // NX: Only add new elements
            if nx && existing.is_some() {
                continue;
            }
            
            // XX: Only update existing elements
            if xx && existing.is_none() {
                continue;
            }
            
            // GT: Only update if new score > current score
            if gt {
                if let Some(old_score) = existing {
                    if score <= old_score {
                        continue;
                    }
                }
            }
            
            // LT: Only update if new score < current score
            if lt {
                if let Some(old_score) = existing {
                    if score >= old_score {
                        continue;
                    }
                }
            }
            
            // Remove old entry if exists
            if let Some(old_score) = existing {
                self.skiplist.remove(&old_score, &member);
            } else {
                added += 1;
            }
            
            // Insert new entry
            self.skiplist.insert(score, member.clone());
            self.members.insert(member, score);
        }
        
        added
    }

    /// Remove members
    pub fn zrem(&mut self, members: impl IntoIterator<Item = Bytes>) -> usize {
        let mut removed = 0;
        
        for member in members {
            if let Some(score) = self.members.remove(&member) {
                self.skiplist.remove(&score, &member);
                removed += 1;
            }
        }
        
        removed
    }

    /// Get score of member
    pub fn zscore(&self, member: &[u8]) -> Option<f64> {
        self.members.get(member).copied()
    }

    /// Increment score
    pub fn zincrby(&mut self, member: Bytes, delta: f64) -> f64 {
        let old_score = self.members.get(&member).copied().unwrap_or(0.0);
        let new_score = old_score + delta;
        
        // Remove old entry if exists
        if self.members.contains_key(&member) {
            self.skiplist.remove(&old_score, &member);
        }
        
        // Insert new entry
        self.skiplist.insert(new_score, member.clone());
        self.members.insert(member, new_score);
        
        new_score
    }

    /// Get rank of member (0-based, ascending)
    pub fn zrank(&self, member: &[u8]) -> Option<usize> {
        let score = self.members.get(member)?;
        self.skiplist.rank(score, member)
    }

    /// Get reverse rank (0-based, descending)
    pub fn zrevrank(&self, member: &[u8]) -> Option<usize> {
        let rank = self.zrank(member)?;
        Some(self.len() - 1 - rank)
    }

    /// Get range by index (ascending)
    pub fn zrange(&self, start: i64, stop: i64, with_scores: bool) -> Vec<(Bytes, Option<f64>)> {
        let len = self.len() as i64;
        
        let start = if start < 0 { (len + start).max(0) } else { start } as usize;
        let stop = if stop < 0 { len + stop } else { stop } as usize;
        
        if start > stop || start >= self.len() {
            return Vec::new();
        }
        
        let stop = stop.min(self.len() - 1);
        
        self.skiplist
            .range(start, stop + 1)
            .map(|(score, member)| {
                (member.clone(), if with_scores { Some(*score) } else { None })
            })
            .collect()
    }

    /// Get range by index (descending)
    pub fn zrevrange(&self, start: i64, stop: i64, with_scores: bool) -> Vec<(Bytes, Option<f64>)> {
        let mut result = self.zrange(
            -(stop + 1),
            -(start + 1),
            with_scores,
        );
        result.reverse();
        result
    }

    /// Get range by score
    pub fn zrangebyscore(&self, min: f64, max: f64, with_scores: bool, offset: usize, count: Option<usize>) -> Vec<(Bytes, Option<f64>)> {
        self.skiplist
            .range_by_score(min, max)
            .skip(offset)
            .take(count.unwrap_or(usize::MAX))
            .map(|(score, member)| {
                (member.clone(), if with_scores { Some(*score) } else { None })
            })
            .collect()
    }

    /// Count members in score range
    pub fn zcount(&self, min: f64, max: f64) -> usize {
        self.skiplist.range_by_score(min, max).count()
    }

    /// Get member by rank
    pub fn zrange_single(&self, rank: usize) -> Option<(f64, Bytes)> {
        self.skiplist.get_by_rank(rank).map(|(s, m)| (*s, m.clone()))
    }

    /// Remove members by rank range
    pub fn zremrangebyrank(&mut self, start: i64, stop: i64) -> usize {
        let len = self.len() as i64;
        
        let start = if start < 0 { (len + start).max(0) } else { start } as usize;
        let stop = if stop < 0 { len + stop } else { stop } as usize;
        
        if start > stop || start >= self.len() {
            return 0;
        }
        
        let stop = stop.min(self.len() - 1);
        
        let to_remove: Vec<_> = self.skiplist
            .range(start, stop + 1)
            .map(|(s, m)| (*s, m.clone()))
            .collect();
        
        for (score, member) in &to_remove {
            self.skiplist.remove(score, member);
            self.members.remove(member);
        }
        
        to_remove.len()
    }

    /// Remove members by score range
    pub fn zremrangebyscore(&mut self, min: f64, max: f64) -> usize {
        let to_remove: Vec<_> = self.skiplist
            .range_by_score(min, max)
            .map(|(s, m)| (*s, m.clone()))
            .collect();
        
        for (score, member) in &to_remove {
            self.skiplist.remove(score, member);
            self.members.remove(member);
        }
        
        to_remove.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_operations() {
        let mut s = StringValue::from("hello");
        assert_eq!(s.as_str(), Some("hello"));
        assert_eq!(s.len(), 5);
        
        s.append(b" world");
        assert_eq!(s.as_str(), Some("hello world"));
    }

    #[test]
    fn test_string_incr() {
        let mut s = StringValue::from("10");
        assert_eq!(s.incr(5).unwrap(), 15);
        assert_eq!(s.incr(-3).unwrap(), 12);
    }

    #[test]
    fn test_list_operations() {
        let mut l = ListValue::new();
        l.lpush(vec![Bytes::from("a"), Bytes::from("b")]);
        assert_eq!(l.len(), 2);
        
        l.rpush(vec![Bytes::from("c")]);
        assert_eq!(l.len(), 3);
        
        let range = l.lrange(0, -1);
        assert_eq!(range.len(), 3);
    }

    #[test]
    fn test_set_operations() {
        let mut s = SetValue::new();
        assert_eq!(s.sadd(vec![Bytes::from("a"), Bytes::from("b"), Bytes::from("a")]), 2);
        assert_eq!(s.len(), 2);
        assert!(s.sismember(b"a"));
        assert!(!s.sismember(b"c"));
    }

    #[test]
    fn test_hash_operations() {
        let mut h = HashValue::new();
        assert!(h.hset(Bytes::from("field1"), Bytes::from("value1")));
        assert!(!h.hset(Bytes::from("field1"), Bytes::from("value2")));
        
        assert_eq!(h.hget(b"field1").map(|v| v.as_ref()), Some(b"value2".as_slice()));
        assert!(h.hexists(b"field1"));
        assert!(!h.hexists(b"field2"));
    }

    #[test]
    fn test_sorted_set_operations() {
        let mut z = SortedSetValue::new();
        z.zadd(vec![(1.0, Bytes::from("a")), (2.0, Bytes::from("b")), (3.0, Bytes::from("c"))], false, false, false, false);
        
        assert_eq!(z.len(), 3);
        assert_eq!(z.zscore(b"b"), Some(2.0));
        assert_eq!(z.zrank(b"b"), Some(1));
        
        let range = z.zrange(0, -1, true);
        assert_eq!(range.len(), 3);
    }
}
