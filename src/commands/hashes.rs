//! Hash command implementations

use bytes::Bytes;

use crate::protocol::RespValue;
use super::{CommandContext, check_args, parse_int, parse_float, wrong_type_error};

/// HSET key field value [field value ...]
pub fn cmd_hset(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, None) {
        return e;
    }
    if (args.len() - 1) % 2 != 0 {
        return RespValue::error("ERR wrong number of arguments for HSET");
    }
    
    let key = args[0].clone();
    let pairs: Vec<(Bytes, Bytes)> = args[1..]
        .chunks(2)
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect();
    
    match ctx.store.with_hash(&key, true, |hash| {
        hash.hmset(pairs)
    }) {
        Ok(added) => RespValue::integer(added as i64),
        Err(e) => RespValue::error(e),
    }
}

/// HGET key field
pub fn cmd_hget(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| {
        hash.hget(&args[1]).cloned()
    }) {
        Ok(Some(v)) => RespValue::bulk_string(v),
        Ok(None) => RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::null_bulk_string(),
    }
}

/// HMSET key field value [field value ...] (deprecated, same as HSET)
pub fn cmd_hmset(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, None) {
        return e;
    }
    if (args.len() - 1) % 2 != 0 {
        return RespValue::error("ERR wrong number of arguments for HMSET");
    }
    
    let key = args[0].clone();
    let pairs: Vec<(Bytes, Bytes)> = args[1..]
        .chunks(2)
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect();
    
    match ctx.store.with_hash(&key, true, |hash| {
        hash.hmset(pairs);
    }) {
        Ok(()) => RespValue::simple_string("OK"),
        Err(e) => RespValue::error(e),
    }
}

/// HMGET key field [field ...]
pub fn cmd_hmget(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let fields: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_hash(&args[0], false, |hash| {
        hash.hmget(fields)
    }) {
        Ok(values) => {
            RespValue::array(
                values
                    .into_iter()
                    .map(|v| match v {
                        Some(b) => RespValue::bulk_string(b),
                        None => RespValue::null_bulk_string(),
                    })
                    .collect()
            )
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => {
            // Return nulls for all fields
            RespValue::array(
                args[1..].iter().map(|_| RespValue::null_bulk_string()).collect()
            )
        }
    }
}

/// HGETALL key
pub fn cmd_hgetall(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| {
        hash.hgetall()
    }) {
        Ok(pairs) => {
            let mut result = Vec::with_capacity(pairs.len() * 2);
            for (k, v) in pairs {
                result.push(RespValue::bulk_string(k));
                result.push(RespValue::bulk_string(v));
            }
            RespValue::array(result)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// HDEL key field [field ...]
pub fn cmd_hdel(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let fields: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_hash(&args[0], false, |hash| {
        hash.hdel(fields)
    }) {
        Ok(deleted) => {
            // Clean up empty hashes
            if ctx.store.with_hash(&args[0], false, |h| h.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::integer(deleted as i64)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// HEXISTS key field
pub fn cmd_hexists(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| {
        hash.hexists(&args[1])
    }) {
        Ok(true) => RespValue::integer(1),
        Ok(false) => RespValue::integer(0),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// HLEN key
pub fn cmd_hlen(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| hash.len()) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// HKEYS key
pub fn cmd_hkeys(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| hash.hkeys()) {
        Ok(keys) => RespValue::array(keys.into_iter().map(RespValue::bulk_string).collect()),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// HVALS key
pub fn cmd_hvals(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| hash.hvals()) {
        Ok(vals) => RespValue::array(vals.into_iter().map(RespValue::bulk_string).collect()),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// HINCRBY key field increment
pub fn cmd_hincrby(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let delta = match parse_int(&args[2]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_hash(&args[0], true, |hash| {
        hash.hincrby(args[1].clone(), delta)
    }) {
        Ok(Ok(v)) => RespValue::integer(v),
        Ok(Err(e)) => RespValue::error(format!("ERR {}", e)),
        Err(e) => RespValue::error(e),
    }
}

/// HINCRBYFLOAT key field increment
pub fn cmd_hincrbyfloat(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let delta = match parse_float(&args[2]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_hash(&args[0], true, |hash| {
        hash.hincrbyfloat(args[1].clone(), delta)
    }) {
        Ok(Ok(v)) => RespValue::bulk_string(format!("{}", v)),
        Ok(Err(e)) => RespValue::error(format!("ERR {}", e)),
        Err(e) => RespValue::error(e),
    }
}

/// HSETNX key field value
pub fn cmd_hsetnx(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], true, |hash| {
        hash.hsetnx(args[1].clone(), args[2].clone())
    }) {
        Ok(true) => RespValue::integer(1),
        Ok(false) => RespValue::integer(0),
        Err(e) => RespValue::error(e),
    }
}

/// HSTRLEN key field
pub fn cmd_hstrlen(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_hash(&args[0], false, |hash| hash.hstrlen(&args[1])) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}
