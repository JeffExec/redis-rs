//! List command implementations

use bytes::Bytes;

use crate::protocol::RespValue;
use super::{CommandContext, check_args, parse_int, wrong_type_error};

/// LPUSH key element [element ...]
pub fn cmd_lpush(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let key = args[0].clone();
    let values: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_list(&key, true, |list| {
        list.lpush(values)
    }) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) => RespValue::error(e),
    }
}

/// RPUSH key element [element ...]
pub fn cmd_rpush(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let key = args[0].clone();
    let values: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_list(&key, true, |list| {
        list.rpush(values)
    }) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) => RespValue::error(e),
    }
}

/// LPOP key [count]
pub fn cmd_lpop(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(2)) {
        return e;
    }
    
    let count = if args.len() > 1 {
        match parse_int(&args[1]) {
            Ok(c) if c > 0 => Some(c as usize),
            Ok(_) => return RespValue::error("ERR value is out of range, must be positive"),
            Err(e) => return e,
        }
    } else {
        None
    };
    
    match ctx.store.with_list(&args[0], false, |list| {
        if let Some(count) = count {
            let popped = list.lpop(count);
            if popped.is_empty() {
                RespValue::null_array()
            } else {
                RespValue::array(popped.into_iter().map(RespValue::bulk_string).collect())
            }
        } else {
            let popped = list.lpop(1);
            if let Some(v) = popped.into_iter().next() {
                RespValue::bulk_string(v)
            } else {
                RespValue::null_bulk_string()
            }
        }
    }) {
        Ok(resp) => {
            // Clean up empty lists
            if ctx.store.with_list(&args[0], false, |l| l.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            resp
        }
        Err(_) => {
            if count.is_some() {
                RespValue::null_array()
            } else {
                RespValue::null_bulk_string()
            }
        }
    }
}

/// RPOP key [count]
pub fn cmd_rpop(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(2)) {
        return e;
    }
    
    let count = if args.len() > 1 {
        match parse_int(&args[1]) {
            Ok(c) if c > 0 => Some(c as usize),
            Ok(_) => return RespValue::error("ERR value is out of range, must be positive"),
            Err(e) => return e,
        }
    } else {
        None
    };
    
    match ctx.store.with_list(&args[0], false, |list| {
        if let Some(count) = count {
            let popped = list.rpop(count);
            if popped.is_empty() {
                RespValue::null_array()
            } else {
                RespValue::array(popped.into_iter().map(RespValue::bulk_string).collect())
            }
        } else {
            let popped = list.rpop(1);
            if let Some(v) = popped.into_iter().next() {
                RespValue::bulk_string(v)
            } else {
                RespValue::null_bulk_string()
            }
        }
    }) {
        Ok(resp) => {
            // Clean up empty lists
            if ctx.store.with_list(&args[0], false, |l| l.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            resp
        }
        Err(_) => {
            if count.is_some() {
                RespValue::null_array()
            } else {
                RespValue::null_bulk_string()
            }
        }
    }
}

/// LRANGE key start stop
pub fn cmd_lrange(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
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
    
    match ctx.store.with_list(&args[0], false, |list| {
        list.lrange(start, stop)
    }) {
        Ok(items) => RespValue::array(items.into_iter().map(RespValue::bulk_string).collect()),
        Err(_) => RespValue::array(vec![]),
    }
}

/// LLEN key
pub fn cmd_llen(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_list(&args[0], false, |list| list.len()) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// LINDEX key index
pub fn cmd_lindex(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let index = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_list(&args[0], false, |list| {
        list.lindex(index).cloned()
    }) {
        Ok(Some(v)) => RespValue::bulk_string(v),
        Ok(None) => RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::null_bulk_string(),
    }
}

/// LSET key index element
pub fn cmd_lset(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let index = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_list(&args[0], false, |list| {
        list.lset(index, args[2].clone())
    }) {
        Ok(true) => RespValue::simple_string("OK"),
        Ok(false) => RespValue::error("ERR index out of range"),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::error("ERR no such key"),
    }
}

/// LINSERT key BEFORE|AFTER pivot element
pub fn cmd_linsert(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 4, Some(4)) {
        return e;
    }
    
    let position = std::str::from_utf8(&args[1]).unwrap_or("").to_uppercase();
    let before = match position.as_str() {
        "BEFORE" => true,
        "AFTER" => false,
        _ => return RespValue::error("ERR syntax error"),
    };
    
    match ctx.store.with_list(&args[0], false, |list| {
        list.linsert(before, &args[2], args[3].clone())
    }) {
        Ok(len) => RespValue::integer(len),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// LREM key count element
pub fn cmd_lrem(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    let count = match parse_int(&args[1]) {
        Ok(v) => v,
        Err(e) => return e,
    };
    
    match ctx.store.with_list(&args[0], false, |list| {
        list.lrem(count, &args[2])
    }) {
        Ok(removed) => {
            // Clean up empty lists
            if ctx.store.with_list(&args[0], false, |l| l.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::integer(removed as i64)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// LTRIM key start stop
pub fn cmd_ltrim(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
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
    
    match ctx.store.with_list(&args[0], false, |list| {
        list.ltrim(start, stop);
    }) {
        Ok(()) => {
            // Clean up empty lists
            if ctx.store.with_list(&args[0], false, |l| l.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::simple_string("OK")
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::simple_string("OK"),
    }
}

/// RPOPLPUSH source destination
pub fn cmd_rpoplpush(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    // Pop from source
    let value = match ctx.store.with_list(&args[0], false, |list| {
        list.rpop(1).into_iter().next()
    }) {
        Ok(Some(v)) => v,
        Ok(None) => return RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => return wrong_type_error(),
        Err(_) => return RespValue::null_bulk_string(),
    };
    
    // Clean up empty source list
    if ctx.store.with_list(&args[0], false, |l| l.is_empty()).unwrap_or(false) {
        ctx.store.del(&args[0]);
    }
    
    // Push to destination
    match ctx.store.with_list(&args[1], true, |list| {
        list.lpush(vec![value.clone()]);
    }) {
        Ok(()) => RespValue::bulk_string(value),
        Err(e) => RespValue::error(e),
    }
}

/// LMOVE source destination LEFT|RIGHT LEFT|RIGHT
pub fn cmd_lmove(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 4, Some(4)) {
        return e;
    }
    
    let wherefrom = std::str::from_utf8(&args[2]).unwrap_or("").to_uppercase();
    let whereto = std::str::from_utf8(&args[3]).unwrap_or("").to_uppercase();
    
    let pop_left = match wherefrom.as_str() {
        "LEFT" => true,
        "RIGHT" => false,
        _ => return RespValue::error("ERR syntax error"),
    };
    
    let push_left = match whereto.as_str() {
        "LEFT" => true,
        "RIGHT" => false,
        _ => return RespValue::error("ERR syntax error"),
    };
    
    // Pop from source
    let value = match ctx.store.with_list(&args[0], false, |list| {
        if pop_left {
            list.lpop(1).into_iter().next()
        } else {
            list.rpop(1).into_iter().next()
        }
    }) {
        Ok(Some(v)) => v,
        Ok(None) => return RespValue::null_bulk_string(),
        Err(e) if e.contains("WRONGTYPE") => return wrong_type_error(),
        Err(_) => return RespValue::null_bulk_string(),
    };
    
    // Clean up empty source list
    if ctx.store.with_list(&args[0], false, |l| l.is_empty()).unwrap_or(false) {
        ctx.store.del(&args[0]);
    }
    
    // Push to destination
    match ctx.store.with_list(&args[1], true, |list| {
        if push_left {
            list.lpush(vec![value.clone()]);
        } else {
            list.rpush(vec![value.clone()]);
        }
    }) {
        Ok(()) => RespValue::bulk_string(value),
        Err(e) => RespValue::error(e),
    }
}
