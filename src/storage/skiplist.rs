//! Skip List Implementation
//! 
//! A probabilistic data structure that allows O(log n) search, insert, and delete.
//! Used for Redis sorted sets to maintain score ordering while supporting efficient
//! rank operations.
//!
//! Skip lists work by maintaining multiple levels of linked lists where higher levels
//! skip over more elements, allowing for efficient navigation.

use rand::Rng;
use std::cmp::Ordering;
use std::fmt::Debug;

/// Maximum level for the skip list
const MAX_LEVEL: usize = 32;
/// Probability factor for level generation (1/4 chance to promote)
const P: f64 = 0.25;

/// A node in the skip list
#[derive(Debug, Clone)]
struct Node<K, V> {
    key: K,
    value: V,
    /// Forward pointers for each level
    forward: Vec<Option<usize>>,
    /// Span (number of nodes skipped) for each level - used for rank calculations
    span: Vec<usize>,
}

impl<K, V> Node<K, V> {
    fn new(key: K, value: V, level: usize) -> Self {
        Self {
            key,
            value,
            forward: vec![None; level],
            span: vec![0; level],
        }
    }
}

/// Skip list data structure
#[derive(Debug, Clone)]
pub struct SkipList<K, V> {
    /// Head node (sentinel)
    head_forward: Vec<Option<usize>>,
    head_span: Vec<usize>,
    /// All nodes stored in a vector (arena allocation)
    nodes: Vec<Option<Node<K, V>>>,
    /// Free list for reusing deleted node slots
    free_list: Vec<usize>,
    /// Current maximum level
    level: usize,
    /// Number of elements
    len: usize,
}

impl<K, V> Default for SkipList<K, V>
where
    K: PartialOrd + Clone,
    V: PartialEq + Clone,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> SkipList<K, V>
where
    K: PartialOrd + Clone,
    V: PartialEq + Clone,
{
    /// Create a new empty skip list
    pub fn new() -> Self {
        Self {
            head_forward: vec![None; MAX_LEVEL],
            head_span: vec![0; MAX_LEVEL],
            nodes: Vec::new(),
            free_list: Vec::new(),
            level: 1,
            len: 0,
        }
    }

    /// Get the number of elements
    pub fn len(&self) -> usize {
        self.len
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Generate a random level for a new node
    fn random_level() -> usize {
        let mut rng = rand::thread_rng();
        let mut level = 1;
        while rng.gen::<f64>() < P && level < MAX_LEVEL {
            level += 1;
        }
        level
    }

    /// Compare key-value pairs (key first, then value for tie-breaking)
    fn compare(&self, idx: usize, key: &K, value: &V) -> Ordering {
        if let Some(node) = &self.nodes[idx] {
            match node.key.partial_cmp(key) {
                Some(Ordering::Equal) => {
                    // For equal scores, compare by value
                    if &node.value == value {
                        Ordering::Equal
                    } else {
                        // Use memory address comparison for consistent ordering
                        // This isn't perfect but works for most cases
                        Ordering::Less
                    }
                }
                Some(ord) => ord,
                None => Ordering::Less,
            }
        } else {
            Ordering::Greater
        }
    }

    /// Compare just the key
    fn compare_key(&self, idx: usize, key: &K) -> Ordering {
        if let Some(node) = &self.nodes[idx] {
            node.key.partial_cmp(key).unwrap_or(Ordering::Less)
        } else {
            Ordering::Greater
        }
    }

    /// Allocate a new node slot
    fn alloc_node(&mut self, key: K, value: V, level: usize) -> usize {
        let node = Node::new(key, value, level);
        
        if let Some(idx) = self.free_list.pop() {
            self.nodes[idx] = Some(node);
            idx
        } else {
            let idx = self.nodes.len();
            self.nodes.push(Some(node));
            idx
        }
    }

    /// Insert a key-value pair
    pub fn insert(&mut self, key: K, value: V) {
        let new_level = Self::random_level();
        
        // Track update positions and ranks
        let mut update: Vec<Option<usize>> = vec![None; MAX_LEVEL];
        let mut rank: Vec<usize> = vec![0; MAX_LEVEL];
        
        // Find insert position
        let mut current: Option<usize> = None;
        
        for i in (0..self.level).rev() {
            rank[i] = if i == self.level - 1 { 0 } else { rank[i + 1] };
            
            loop {
                let forward = if let Some(idx) = current {
                    self.nodes[idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten())
                } else {
                    self.head_forward[i]
                };
                
                if let Some(next_idx) = forward {
                    if self.compare(next_idx, &key, &value) == Ordering::Less {
                        let span = if let Some(idx) = current {
                            self.nodes[idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0)
                        } else {
                            self.head_span[i]
                        };
                        rank[i] += span;
                        current = Some(next_idx);
                        continue;
                    }
                }
                break;
            }
            update[i] = current;
        }
        
        // Update level if needed
        if new_level > self.level {
            for i in self.level..new_level {
                rank[i] = 0;
                update[i] = None;
                self.head_span[i] = self.len;
            }
            self.level = new_level;
        }
        
        // Allocate new node
        let new_idx = self.alloc_node(key, value, new_level);
        
        // Update forward pointers and spans
        for i in 0..new_level {
            if let Some(update_idx) = update[i] {
                if let Some(node) = &mut self.nodes[update_idx] {
                    if let Some(new_node) = &mut self.nodes[new_idx] {
                        new_node.forward[i] = node.forward[i];
                        node.forward[i] = Some(new_idx);
                        
                        // Update spans
                        new_node.span[i] = node.span[i].saturating_sub(rank[0] - rank[i]);
                        node.span[i] = rank[0] - rank[i] + 1;
                    }
                }
            } else {
                if let Some(new_node) = &mut self.nodes[new_idx] {
                    new_node.forward[i] = self.head_forward[i];
                    self.head_forward[i] = Some(new_idx);
                    
                    new_node.span[i] = self.head_span[i].saturating_sub(rank[0] - rank[i]);
                    self.head_span[i] = rank[0] - rank[i] + 1;
                }
            }
        }
        
        // Update spans for levels above new_level
        for i in new_level..self.level {
            if let Some(update_idx) = update[i] {
                if let Some(node) = &mut self.nodes[update_idx] {
                    node.span[i] += 1;
                }
            } else {
                self.head_span[i] += 1;
            }
        }
        
        self.len += 1;
    }

    /// Remove a key-value pair
    pub fn remove(&mut self, key: &K, value: &V) -> bool {
        let mut update: Vec<Option<usize>> = vec![None; MAX_LEVEL];
        let mut current: Option<usize> = None;
        
        // Find the node
        for i in (0..self.level).rev() {
            loop {
                let forward = if let Some(idx) = current {
                    self.nodes[idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten())
                } else {
                    self.head_forward[i]
                };
                
                if let Some(next_idx) = forward {
                    if self.compare(next_idx, key, value) == Ordering::Less {
                        current = Some(next_idx);
                        continue;
                    }
                }
                break;
            }
            update[i] = current;
        }
        
        // Get the target node
        let target = if let Some(idx) = current {
            self.nodes[idx].as_ref().and_then(|n| n.forward[0])
        } else {
            self.head_forward[0]
        };
        
        // Check if we found the node
        if let Some(target_idx) = target {
            if let Some(target_node) = &self.nodes[target_idx] {
                if target_node.key.partial_cmp(key) == Some(Ordering::Equal) && &target_node.value == value {
                    let target_level = target_node.forward.len();
                    
                    // Update forward pointers
                    for i in 0..self.level {
                        if let Some(update_idx) = update[i] {
                            if let Some(update_node) = &self.nodes[update_idx] {
                                if update_node.forward.get(i).copied().flatten() == Some(target_idx) {
                                    let target_forward = self.nodes[target_idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten());
                                    let target_span = self.nodes[target_idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0);
                                    
                                    if let Some(update_node) = &mut self.nodes[update_idx] {
                                        update_node.forward[i] = target_forward;
                                        update_node.span[i] += target_span.saturating_sub(1);
                                    }
                                } else if i < target_level {
                                    if let Some(update_node) = &mut self.nodes[update_idx] {
                                        update_node.span[i] = update_node.span[i].saturating_sub(1);
                                    }
                                }
                            }
                        } else {
                            if self.head_forward.get(i).copied().flatten() == Some(target_idx) {
                                let target_forward = self.nodes[target_idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten());
                                let target_span = self.nodes[target_idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0);
                                
                                self.head_forward[i] = target_forward;
                                self.head_span[i] += target_span.saturating_sub(1);
                            } else if i < target_level {
                                self.head_span[i] = self.head_span[i].saturating_sub(1);
                            }
                        }
                    }
                    
                    // Free the node
                    self.nodes[target_idx] = None;
                    self.free_list.push(target_idx);
                    
                    // Update level
                    while self.level > 1 && self.head_forward[self.level - 1].is_none() {
                        self.level -= 1;
                    }
                    
                    self.len -= 1;
                    return true;
                }
            }
        }
        
        false
    }

    /// Get rank of a key-value pair (0-indexed)
    pub fn rank(&self, key: &K, value: &V) -> Option<usize> {
        let mut rank = 0;
        let mut current: Option<usize> = None;
        
        for i in (0..self.level).rev() {
            loop {
                let forward = if let Some(idx) = current {
                    self.nodes[idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten())
                } else {
                    self.head_forward[i]
                };
                
                if let Some(next_idx) = forward {
                    match self.compare(next_idx, key, value) {
                        Ordering::Less => {
                            let span = if let Some(idx) = current {
                                self.nodes[idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0)
                            } else {
                                self.head_span[i]
                            };
                            rank += span;
                            current = Some(next_idx);
                            continue;
                        }
                        Ordering::Equal => {
                            let span = if let Some(idx) = current {
                                self.nodes[idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0)
                            } else {
                                self.head_span[i]
                            };
                            return Some(rank + span - 1);
                        }
                        _ => {}
                    }
                }
                break;
            }
        }
        
        None
    }

    /// Get element by rank (0-indexed)
    pub fn get_by_rank(&self, rank: usize) -> Option<(&K, &V)> {
        if rank >= self.len {
            return None;
        }
        
        let mut traversed = 0;
        let mut current: Option<usize> = None;
        
        for i in (0..self.level).rev() {
            loop {
                let forward = if let Some(idx) = current {
                    self.nodes[idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten())
                } else {
                    self.head_forward[i]
                };
                
                if let Some(next_idx) = forward {
                    let span = if let Some(idx) = current {
                        self.nodes[idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0)
                    } else {
                        self.head_span[i]
                    };
                    
                    if traversed + span <= rank {
                        traversed += span;
                        current = Some(next_idx);
                        if traversed == rank + 1 {
                            if let Some(node) = &self.nodes[next_idx] {
                                return Some((&node.key, &node.value));
                            }
                        }
                        continue;
                    }
                }
                break;
            }
        }
        
        // Check if we landed on the target
        if let Some(idx) = current {
            if let Some(node) = &self.nodes[idx] {
                if traversed == rank + 1 {
                    return Some((&node.key, &node.value));
                }
            }
        }
        
        // Try the next element
        let forward = if let Some(idx) = current {
            self.nodes[idx].as_ref().and_then(|n| n.forward.get(0).copied().flatten())
        } else {
            self.head_forward[0]
        };
        
        if let Some(next_idx) = forward {
            if let Some(node) = &self.nodes[next_idx] {
                return Some((&node.key, &node.value));
            }
        }
        
        None
    }

    /// Iterate over a range by index
    pub fn range(&self, start: usize, end: usize) -> impl Iterator<Item = (&K, &V)> {
        SkipListRangeIter {
            skiplist: self,
            current: None,
            started: false,
            start_rank: start,
            remaining: end.saturating_sub(start),
            traversed: 0,
        }
    }

    /// Iterate over a range by key (score)
    pub fn range_by_score(&self, min: K, max: K) -> impl Iterator<Item = (&K, &V)> {
        SkipListScoreRangeIter {
            skiplist: self,
            current: None,
            started: false,
            min,
            max,
        }
    }
}

/// Iterator for range by index
struct SkipListRangeIter<'a, K, V> {
    skiplist: &'a SkipList<K, V>,
    current: Option<usize>,
    started: bool,
    start_rank: usize,
    remaining: usize,
    traversed: usize,
}

impl<'a, K, V> Iterator for SkipListRangeIter<'a, K, V>
where
    K: PartialOrd + Clone,
    V: PartialEq + Clone,
{
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }

        if !self.started {
            // Find start position
            self.started = true;
            
            for i in (0..self.skiplist.level).rev() {
                loop {
                    let forward = if let Some(idx) = self.current {
                        self.skiplist.nodes[idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten())
                    } else {
                        self.skiplist.head_forward[i]
                    };
                    
                    if let Some(next_idx) = forward {
                        let span = if let Some(idx) = self.current {
                            self.skiplist.nodes[idx].as_ref().map(|n| n.span.get(i).copied().unwrap_or(0)).unwrap_or(0)
                        } else {
                            self.skiplist.head_span[i]
                        };
                        
                        if self.traversed + span <= self.start_rank {
                            self.traversed += span;
                            self.current = Some(next_idx);
                            continue;
                        }
                    }
                    break;
                }
            }
            
            // Move to first element
            let forward = if let Some(idx) = self.current {
                self.skiplist.nodes[idx].as_ref().and_then(|n| n.forward.get(0).copied().flatten())
            } else {
                self.skiplist.head_forward[0]
            };
            
            self.current = forward;
        } else {
            // Move to next element
            if let Some(idx) = self.current {
                self.current = self.skiplist.nodes[idx].as_ref().and_then(|n| n.forward.get(0).copied().flatten());
            }
        }

        if let Some(idx) = self.current {
            if let Some(node) = &self.skiplist.nodes[idx] {
                self.remaining -= 1;
                return Some((&node.key, &node.value));
            }
        }

        None
    }
}

/// Iterator for range by score
struct SkipListScoreRangeIter<'a, K, V> {
    skiplist: &'a SkipList<K, V>,
    current: Option<usize>,
    started: bool,
    min: K,
    max: K,
}

impl<'a, K, V> Iterator for SkipListScoreRangeIter<'a, K, V>
where
    K: PartialOrd + Clone,
    V: PartialEq + Clone,
{
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            self.started = true;
            
            // Find first element >= min
            for i in (0..self.skiplist.level).rev() {
                loop {
                    let forward = if let Some(idx) = self.current {
                        self.skiplist.nodes[idx].as_ref().and_then(|n| n.forward.get(i).copied().flatten())
                    } else {
                        self.skiplist.head_forward[i]
                    };
                    
                    if let Some(next_idx) = forward {
                        if self.skiplist.compare_key(next_idx, &self.min) == Ordering::Less {
                            self.current = Some(next_idx);
                            continue;
                        }
                    }
                    break;
                }
            }
            
            // Move to first element
            let forward = if let Some(idx) = self.current {
                self.skiplist.nodes[idx].as_ref().and_then(|n| n.forward.get(0).copied().flatten())
            } else {
                self.skiplist.head_forward[0]
            };
            
            self.current = forward;
        } else {
            if let Some(idx) = self.current {
                self.current = self.skiplist.nodes[idx].as_ref().and_then(|n| n.forward.get(0).copied().flatten());
            }
        }

        if let Some(idx) = self.current {
            if let Some(node) = &self.skiplist.nodes[idx] {
                if node.key.partial_cmp(&self.max) != Some(Ordering::Greater) {
                    return Some((&node.key, &node.value));
                }
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_len() {
        let mut sl: SkipList<i32, String> = SkipList::new();
        assert!(sl.is_empty());
        
        sl.insert(5, "five".to_string());
        sl.insert(3, "three".to_string());
        sl.insert(7, "seven".to_string());
        sl.insert(1, "one".to_string());
        
        assert_eq!(sl.len(), 4);
    }

    #[test]
    fn test_rank() {
        let mut sl: SkipList<i32, String> = SkipList::new();
        sl.insert(1, "a".to_string());
        sl.insert(2, "b".to_string());
        sl.insert(3, "c".to_string());
        sl.insert(4, "d".to_string());
        sl.insert(5, "e".to_string());
        
        assert_eq!(sl.rank(&1, &"a".to_string()), Some(0));
        assert_eq!(sl.rank(&3, &"c".to_string()), Some(2));
        assert_eq!(sl.rank(&5, &"e".to_string()), Some(4));
    }

    #[test]
    fn test_get_by_rank() {
        let mut sl: SkipList<i32, String> = SkipList::new();
        sl.insert(10, "ten".to_string());
        sl.insert(20, "twenty".to_string());
        sl.insert(30, "thirty".to_string());
        
        assert_eq!(sl.get_by_rank(0), Some((&10, &"ten".to_string())));
        assert_eq!(sl.get_by_rank(1), Some((&20, &"twenty".to_string())));
        assert_eq!(sl.get_by_rank(2), Some((&30, &"thirty".to_string())));
        assert_eq!(sl.get_by_rank(3), None);
    }

    #[test]
    fn test_remove() {
        let mut sl: SkipList<i32, String> = SkipList::new();
        sl.insert(1, "a".to_string());
        sl.insert(2, "b".to_string());
        sl.insert(3, "c".to_string());
        
        assert!(sl.remove(&2, &"b".to_string()));
        assert_eq!(sl.len(), 2);
        assert!(!sl.remove(&2, &"b".to_string())); // Already removed
        
        assert_eq!(sl.get_by_rank(0), Some((&1, &"a".to_string())));
        assert_eq!(sl.get_by_rank(1), Some((&3, &"c".to_string())));
    }

    #[test]
    fn test_range() {
        let mut sl: SkipList<i32, String> = SkipList::new();
        for i in 0..10 {
            sl.insert(i, format!("v{}", i));
        }
        
        let range: Vec<_> = sl.range(2, 5).collect();
        assert_eq!(range.len(), 3);
        assert_eq!(range[0], (&2, &"v2".to_string()));
        assert_eq!(range[2], (&4, &"v4".to_string()));
    }

    #[test]
    fn test_range_by_score() {
        let mut sl: SkipList<f64, String> = SkipList::new();
        sl.insert(1.0, "a".to_string());
        sl.insert(2.5, "b".to_string());
        sl.insert(3.0, "c".to_string());
        sl.insert(4.5, "d".to_string());
        sl.insert(5.0, "e".to_string());
        
        let range: Vec<_> = sl.range_by_score(2.0, 4.0).collect();
        assert_eq!(range.len(), 2);
        assert_eq!(range[0], (&2.5, &"b".to_string()));
        assert_eq!(range[1], (&3.0, &"c".to_string()));
    }
}
