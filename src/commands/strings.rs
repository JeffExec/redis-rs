//! String command implementations

use bytes::Bytes;
use std::time::Duration;

use crate::protocol::RespValue;
use crate::storage::{RedisValue, StringValue};
use super::{CommandContext, check_args, parse_int, parse_float, wrong_type_error};

/// GET key
pub fn cmd_get(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.get(&args[0]) {
        Some(RedisValue::String(s)) => RespValue::bulk_string(s.as_bytes().clone()),
        Some(_) => wrong_type_error(),
        None => RespValue::null_bulk_string(),
    }
}

/// SET key value [EX seconds] [PX milliseconds] [NX|XX] [KEEPTTL] [GET]
pub fn cmd_set(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let key = args[0].clone();
    let value = args[1].clone();
    
    let mut ttl: Option<Duration> = None;
    let mut nx = false;
    let mut xx = false;
    let mut keepttl = false;
    let mut get = false;
    
    let mut i = 2;
    while i < args.len() {
        let opt = std::str::from_utf8(&args[i]).unwrap_or("").to_uppercase();
        match opt.as_str() {
            "EX" => {
                i += 1;
                if i >= args.len() {
                    return RespValue::error("ERR syntax error");
                }
                match parse_int(&args[i]) {
                    Ok(secs) if secs > 0 => ttl = Some(Duration::from_secs(secs as u64)),
                    _ => return RespValue::error("ERR invalid expire time in SET"),
                }
            }
            "PX" => {
                i += 1;
                if i >= args.len() {
                    return RespValue::error("ERR syntax error");
                }
                match parse_int(&args[i]) {
                    Ok(ms) if ms > 0 => ttl = Some(Duration::from_millis(ms as u64)),
                    _ => return RespValue::error("ERR invalid expire time in SET"),
                }
            }
            "EXAT" => {
                i += 1;
                if i >= args.len() {
                    return RespValue::error("ERR syntax error");
                }
                match parse_int(&args[i]) {
                    Ok(ts) => {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs() as i64;
                        let diff = ts - now;
                        if diff > 0 {
                            ttl = Some(Duration::from_secs(diff as u64));
                        } else {
                            ttl = Some(Duration::from_millis(1)); // Immediately expire
                        }
                    }
                    _ => return RespValue::error("ERR invalid expire time in SET"),
                }
            }
            "PXAT" => {
                i += 1;
                if i >= args.len() {
                    return RespValue::error("ERR syntax error");
                }
                match parse_int(&args[i]) {
                    Ok(ts) => {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis() as i64;
                        let diff = ts - now;
                        if diff > 0 {
                            ttl = Some(Duration::from_millis(diff as u64));
                        } else {
                            ttl = Some(Duration::from_millis(1));
                        }
                    }
                    _ => return RespValue::error("ERR invalid expire time in SET"),
                }
            }
            "NX" => nx = true,
            "XX" => xx = true,
            "KEEPTTL" => keepttl = true,
            "GET" => get = true,
            _ => return RespValue::error("ERR syntax error"),
        }
        i += 1;
    }
    
    // NX and XX are mutually exclusive
    if nx && xx {
        return RespValue::error("ERR XX and NX options at the same time are not compatible");
    }
    
    // Get old value if GET option
    let old_value = if get {
        ctx.store.get(&key)
    } else {
        None
    };
    
    // Check NX/XX conditions
    let exists = ctx.store.exists(&key);
    if nx && exists {
        return if get {
            match old_value {
                Some(RedisValue::String(s)) => RespValue::bulk_string(s.as_bytes().clone()),
                _ => RespValue::null_bulk_string(),
            }
        } else {
            RespValue::null_bulk_string()
        };
    }
    if xx && !exists {
        return if get {
            RespValue::null_bulk_string()
        } else {
            RespValue::null_bulk_string()
        };
    }
    
    // Handle KEEPTTL
    let final_ttl = if keepttl && exists {
        // Get existing TTL
        let pttl = ctx.store.pttl(&key);
        if pttl > 0 {
            Some(Duration::from_millis(pttl as u64))
        } else {
            ttl
        }
    } else {
        ttl
    };
    
    ctx.store.set_string(key, value, final_ttl);
    
    if get {
        match old_value {
            Some(RedisValue::String(s)) => RespValue::bulk_string(s.as_bytes().clone()),
            Some(_) => wrong_type_error(),
            None => RespValue::null_bulk_string(),
        }
    } else {
        RespValue::simple_string("OK")
    }
}

/// SETNX key value
pub fn cmd_setnx(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    if ctx.store.exists(&args[0]) {
        RespValue::integer(0)
    } else {
        ctx.store.set_string(args[0].clone(), args[1].clone(), None);
        RespValue::integer(1)
    }
}

/// SETEX key seconds value
pub fn cmd_setex(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    match parse_int(&args[1]) {
        Ok(secs) if secs > 0 => {
            ctx.store.set_string(args[0].clone(), args[2].clone(), Some(Duration::from_secs(secs as u64)));
            RespValue::simple_string("OK")
        }
        _ => RespValue::error("ERR invalid expire time in SETEX"),
    }
}

/// PSETEX key milliseconds value
pub fn cmd_psetex(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    match parse_int(&args[1]) {
        Ok(ms) if ms > 0 => {
            ctx.store.set_string(args[0].clone(), args[2].clone(), Some(Duration::from_millis(ms as u64)));
            RespValue::simple_string("OK")
        }
        _ => RespValue::error("ERR invalid expire time in PSETEX"),
    }
}

/// MGET key [key ...]
pub fn cmd_mget(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    let values: Vec<RespValue> = args
        .iter()
        .map(|key| {
            match ctx.store.get(key) {
                Some(RedisValue::String(s)) => RespValue::bulk_string(s.as_bytes().clone()),
                _ => RespValue::null_bulk_string(),
            }
        })
        .collect();
    
    RespValue::array(values)
}

/// MSET key value [key value ...]
pub fn cmd_mset(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    if args.len() % 2 != 0 {
        return RespValue::error("ERR wrong number of arguments for MSET");
    }
    
    for pair in args.chunks(2) {
        ctx.store.set_string(pair[0].clone(), pair[1].clone(), None);
    }
    
    RespValue::simple_string("OK")
}

/// INCR key
pub fn cmd_incr(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.incr(&args[0], 1) {
        Ok(v) => RespValue::integer(v),
        Err(e) => RespValue::error(format!("ERR {}", e)),
    }
}

/// INCRBY key increment
pub fn cmd_incrby(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let delta = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.incr(&args[0], delta) {
        Ok(v) => RespValue::integer(v),
        Err(e) => RespValue::error(format!("ERR {}", e)),
    }
}

/// DECR key
pub fn cmd_decr(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.incr(&args[0], -1) {
        Ok(v) => RespValue::integer(v),
        Err(e) => RespValue::error(format!("ERR {}", e)),
    }
}

/// DECRBY key decrement
pub fn cmd_decrby(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let delta = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.incr(&args[0], -delta) {
        Ok(v) => RespValue::integer(v),
        Err(e) => RespValue::error(format!("ERR {}", e)),
    }
}

/// INCRBYFLOAT key increment
pub fn cmd_incrbyfloat(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let delta = match parse_float(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    // Get or create the value
    match ctx.store.get(&args[0]) {
        Some(RedisValue::String(mut s)) => {
            match s.incr_float(delta) {
                Ok(v) => {
                    ctx.store.set(args[0].clone(), RedisValue::String(s), None);
                    RespValue::bulk_string(format!("{}", v))
                }
                Err(e) => RespValue::error(format!("ERR {}", e)),
            }
        }
        Some(_) => wrong_type_error(),
        None => {
            let s = StringValue::new(format!("{}", delta).into_bytes());
            ctx.store.set(args[0].clone(), RedisValue::String(s), None);
            RespValue::bulk_string(format!("{}", delta))
        }
    }
}

/// APPEND key value
pub fn cmd_append(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.get(&args[0]) {
        Some(RedisValue::String(mut s)) => {
            let len = s.append(&args[1]);
            ctx.store.set(args[0].clone(), RedisValue::String(s), None);
            RespValue::integer(len as i64)
        }
        Some(_) => wrong_type_error(),
        None => {
            let s = StringValue::new(args[1].clone());
            let len = s.len();
            ctx.store.set(args[0].clone(), RedisValue::String(s), None);
            RespValue::integer(len as i64)
        }
    }
}

/// STRLEN key
pub fn cmd_strlen(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.get(&args[0]) {
        Some(RedisValue::String(s)) => RespValue::integer(s.len() as i64),
        Some(_) => wrong_type_error(),
        None => RespValue::integer(0),
    }
}

/// GETRANGE key start end
pub fn cmd_getrange(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let start = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let end = match parse_int(&args[2]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.get(&args[0]) {
        Some(RedisValue::String(s)) => RespValue::bulk_string(s.getrange(start, end)),
        Some(_) => wrong_type_error(),
        None => RespValue::bulk_string(""),
    }
}

/// SETRANGE key offset value
pub fn cmd_setrange(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let offset = match parse_int(&args[1]) {
        Ok(v) if v >= 0 => v as usize,
        _ => return RespValue::error("ERR offset is out of range"),
    };
    
    match ctx.store.get(&args[0]) {
        Some(RedisValue::String(mut s)) => {
            let len = s.setrange(offset, &args[2]);
            ctx.store.set(args[0].clone(), RedisValue::String(s), None);
            RespValue::integer(len as i64)
        }
        Some(_) => wrong_type_error(),
        None => {
            let mut s = StringValue::new(vec![]);
            let len = s.setrange(offset, &args[2]);
            ctx.store.set(args[0].clone(), RedisValue::String(s), None);
            RespValue::integer(len as i64)
        }
    }
}

/// GETSET key value (deprecated but still supported)
pub fn cmd_getset(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let old = ctx.store.get(&args[0]);
    ctx.store.set_string(args[0].clone(), args[1].clone(), None);
    
    match old {
        Some(RedisValue::String(s)) => RespValue::bulk_string(s.as_bytes().clone()),
        Some(_) => wrong_type_error(),
        None => RespValue::null_bulk_string(),
    }
}

/// GETDEL key
pub fn cmd_getdel(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    let old = ctx.store.get(&args[0]);
    ctx.store.del(&args[0]);
    
    match old {
        Some(RedisValue::String(s)) => RespValue::bulk_string(s.as_bytes().clone()),
        Some(_) => wrong_type_error(),
        None => RespValue::null_bulk_string(),
    }
}
