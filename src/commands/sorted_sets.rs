//! Sorted Set command implementations

use bytes::Bytes;

use crate::protocol::RespValue;
use super::{CommandContext, check_args, parse_int, parse_float, wrong_type_error};

/// ZADD key [NX|XX] [GT|LT] [CH] [INCR] score member [score member ...]
pub fn cmd_zadd(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, None) {
        return e;
    }
    
    let key = args[0].clone();
    
    let mut nx = false;
    let mut xx = false;
    let mut gt = false;
    let mut lt = false;
    let mut ch = false;
    let mut incr = false;
    
    let mut i = 1;
    
    // Parse options
    while i < args.len() {
        let opt = std::str::from_utf8(&args[i]).unwrap_or("").to_uppercase();
        match opt.as_str() {
            "NX" => nx = true,
            "XX" => xx = true,
            "GT" => gt = true,
            "LT" => lt = true,
            "CH" => ch = true,
            "INCR" => incr = true,
            _ => break,
        }
        i += 1;
    }
    
    // Validate options
    if nx && xx {
        return RespValue::error("ERR XX and NX options at the same time are not compatible");
    }
    if gt && lt {
        return RespValue::error("ERR GT and LT options at the same time are not compatible");
    }
    
    // Parse score-member pairs
    let remaining = &args[i..];
    if remaining.len() % 2 != 0 || remaining.is_empty() {
        return RespValue::error("ERR syntax error");
    }
    
    let mut pairs: Vec<(f64, Bytes)> = Vec::new();
    for chunk in remaining.chunks(2) {
        let score = match parse_float(&chunk[0]) {
            Ok(s) => s,
            Err(e) => return e,
        };
        pairs.push((score, chunk[1].clone()));
    }
    
    // INCR mode - only one score-member pair allowed
    if incr && pairs.len() != 1 {
        return RespValue::error("ERR INCR option supports a single increment-element pair");
    }
    
    if incr {
        // INCR mode - return new score
        let (delta, member) = pairs.remove(0);
        match ctx.store.with_sorted_set(&key, !xx, |zset| {
            if xx && zset.zscore(&member).is_none() {
                return None;
            }
            if nx && zset.zscore(&member).is_some() {
                return None;
            }
            Some(zset.zincrby(member, delta))
        }) {
            Ok(Some(score)) => RespValue::bulk_string(format!("{}", score)),
            Ok(None) => RespValue::null_bulk_string(),
            Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
            Err(_) => RespValue::null_bulk_string(),
        }
    } else {
        // Normal mode - return count
        match ctx.store.with_sorted_set(&key, true, |zset| {
            let before = if ch { zset.len() } else { 0 };
            let added = zset.zadd(pairs, nx, xx, gt, lt);
            if ch {
                // CH returns the number of elements changed (added + updated)
                zset.len() - before + added
            } else {
                added
            }
        }) {
            Ok(count) => RespValue::integer(count as i64),
            Err(e) => RespValue::error(e),
        }
    }
}

/// ZREM key member [member ...]
pub fn cmd_zrem(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let members: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zrem(members)
    }) {
        Ok(removed) => {
            // Clean up empty sorted sets
            if ctx.store.with_sorted_set(&args[0], false, |z| z.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::integer(removed as i64)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// ZSCORE key member
pub fn cmd_zscore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zscore(&args[1])
    }) {
        Ok(Some(score)) => RespValue::bulk_string(format!("{}", score)),
        Ok(None) => RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::null_bulk_string(),
    }
}

/// ZRANK key member
pub fn cmd_zrank(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zrank(&args[1])
    }) {
        Ok(Some(rank)) => RespValue::integer(rank as i64),
        Ok(None) => RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::null_bulk_string(),
    }
}

/// ZREVRANK key member
pub fn cmd_zrevrank(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zrevrank(&args[1])
    }) {
        Ok(Some(rank)) => RespValue::integer(rank as i64),
        Ok(None) => RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::null_bulk_string(),
    }
}

/// ZRANGE key start stop [WITHSCORES]
pub fn cmd_zrange(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(4)) {
        return e;
    }
    
    let start = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let stop = match parse_int(&args[2]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    let with_scores = args.get(3)
        .map(|a| std::str::from_utf8(a).unwrap_or("").to_uppercase() == "WITHSCORES")
        .unwrap_or(false);
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zrange(start, stop, with_scores)
    }) {
        Ok(items) => {
            let result: Vec<RespValue> = items
                .into_iter()
                .flat_map(|(member, score)| {
                    let mut v = vec![RespValue::bulk_string(member)];
                    if let Some(s) = score {
                        v.push(RespValue::bulk_string(format!("{}", s)));
                    }
                    v
                })
                .collect();
            RespValue::array(result)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// ZREVRANGE key start stop [WITHSCORES]
pub fn cmd_zrevrange(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(4)) {
        return e;
    }
    
    let start = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let stop = match parse_int(&args[2]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    let with_scores = args.get(3)
        .map(|a| std::str::from_utf8(a).unwrap_or("").to_uppercase() == "WITHSCORES")
        .unwrap_or(false);
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zrevrange(start, stop, with_scores)
    }) {
        Ok(items) => {
            let result: Vec<RespValue> = items
                .into_iter()
                .flat_map(|(member, score)| {
                    let mut v = vec![RespValue::bulk_string(member)];
                    if let Some(s) = score {
                        v.push(RespValue::bulk_string(format!("{}", s)));
                    }
                    v
                })
                .collect();
            RespValue::array(result)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// Parse score range (can be -inf, +inf, or a number)
fn parse_score_bound(s: &[u8], is_min: bool) -> Result<f64, RespValue> {
    let s = std::str::from_utf8(s).map_err(|_| RespValue::error("ERR invalid score"))?;
    let s = s.to_lowercase();
    
    match s.as_str() {
        "-inf" => Ok(f64::NEG_INFINITY),
        "+inf" | "inf" => Ok(f64::INFINITY),
        _ => {
            // Handle exclusive bounds (parenthesis prefix)
            if s.starts_with('(') {
                let num: f64 = s[1..].parse().map_err(|_| RespValue::error("ERR invalid score"))?;
                if is_min {
                    Ok(num + f64::EPSILON)
                } else {
                    Ok(num - f64::EPSILON)
                }
            } else {
                s.parse().map_err(|_| RespValue::error("ERR invalid score"))
            }
        }
    }
}

/// ZRANGEBYSCORE key min max [WITHSCORES] [LIMIT offset count]
pub fn cmd_zrangebyscore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, None) {
        return e;
    }
    
    let min = match parse_score_bound(&args[1], true) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let max = match parse_score_bound(&args[2], false) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    let mut with_scores = false;
    let mut offset = 0;
    let mut count = None;
    
    let mut i = 3;
    while i < args.len() {
        let opt = std::str::from_utf8(&args[i]).unwrap_or("").to_uppercase();
        match opt.as_str() {
            "WITHSCORES" => with_scores = true,
            "LIMIT" => {
                if i + 2 >= args.len() {
                    return RespValue::error("ERR syntax error");
                }
                offset = match parse_int(&args[i + 1]) {
                    Ok(o) if o >= 0 => o as usize,
                    _ => return RespValue::error("ERR value is out of range"),
                };
                count = Some(match parse_int(&args[i + 2]) {
                    Ok(c) if c >= 0 => c as usize,
                    _ => return RespValue::error("ERR value is out of range"),
                });
                i += 2;
            }
            _ => return RespValue::error("ERR syntax error"),
        }
        i += 1;
    }
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zrangebyscore(min, max, with_scores, offset, count)
    }) {
        Ok(items) => {
            let result: Vec<RespValue> = items
                .into_iter()
                .flat_map(|(member, score)| {
                    let mut v = vec![RespValue::bulk_string(member)];
                    if let Some(s) = score {
                        v.push(RespValue::bulk_string(format!("{}", s)));
                    }
                    v
                })
                .collect();
            RespValue::array(result)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// ZREVRANGEBYSCORE key max min [WITHSCORES] [LIMIT offset count]
pub fn cmd_zrevrangebyscore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, None) {
        return e;
    }
    
    let max = match parse_score_bound(&args[1], false) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let min = match parse_score_bound(&args[2], true) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    let mut with_scores = false;
    let mut offset = 0;
    let mut count = None;
    
    let mut i = 3;
    while i < args.len() {
        let opt = std::str::from_utf8(&args[i]).unwrap_or("").to_uppercase();
        match opt.as_str() {
            "WITHSCORES" => with_scores = true,
            "LIMIT" => {
                if i + 2 >= args.len() {
                    return RespValue::error("ERR syntax error");
                }
                offset = match parse_int(&args[i + 1]) {
                    Ok(o) if o >= 0 => o as usize,
                    _ => return RespValue::error("ERR value is out of range"),
                };
                count = Some(match parse_int(&args[i + 2]) {
                    Ok(c) if c >= 0 => c as usize,
                    _ => return RespValue::error("ERR value is out of range"),
                });
                i += 2;
            }
            _ => return RespValue::error("ERR syntax error"),
        }
        i += 1;
    }
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        let mut items = zset.zrangebyscore(min, max, with_scores, 0, None);
        items.reverse();
        items.into_iter().skip(offset).take(count.unwrap_or(usize::MAX)).collect::<Vec<_>>()
    }) {
        Ok(items) => {
            let result: Vec<RespValue> = items
                .into_iter()
                .flat_map(|(member, score)| {
                    let mut v = vec![RespValue::bulk_string(member)];
                    if let Some(s) = score {
                        v.push(RespValue::bulk_string(format!("{}", s)));
                    }
                    v
                })
                .collect();
            RespValue::array(result)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// ZCARD key
pub fn cmd_zcard(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| zset.len()) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// ZCOUNT key min max
pub fn cmd_zcount(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let min = match parse_score_bound(&args[1], true) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let max = match parse_score_bound(&args[2], false) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zcount(min, max)
    }) {
        Ok(count) => RespValue::integer(count as i64),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// ZINCRBY key increment member
pub fn cmd_zincrby(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let delta = match parse_float(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_sorted_set(&args[0], true, |zset| {
        zset.zincrby(args[2].clone(), delta)
    }) {
        Ok(score) => RespValue::bulk_string(format!("{}", score)),
        Err(e) => RespValue::error(e),
    }
}

/// ZREMRANGEBYRANK key start stop
pub fn cmd_zremrangebyrank(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let start = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let stop = match parse_int(&args[2]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zremrangebyrank(start, stop)
    }) {
        Ok(removed) => {
            // Clean up empty sorted sets
            if ctx.store.with_sorted_set(&args[0], false, |z| z.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::integer(removed as i64)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// ZREMRANGEBYSCORE key min max
pub fn cmd_zremrangebyscore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let min = match parse_score_bound(&args[1], true) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let max = match parse_score_bound(&args[2], false) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_sorted_set(&args[0], false, |zset| {
        zset.zremrangebyscore(min, max)
    }) {
        Ok(removed) => {
            // Clean up empty sorted sets
            if ctx.store.with_sorted_set(&args[0], false, |z| z.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::integer(removed as i64)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}
