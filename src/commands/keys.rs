//! Key management command implementations

use bytes::Bytes;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::protocol::RespValue;
use super::{CommandContext, check_args, parse_int};

/// DEL key [key ...]
pub fn cmd_del(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    let deleted = ctx.store.del_multi(args);
    RespValue::integer(deleted as i64)
}

/// EXISTS key [key ...]
pub fn cmd_exists(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    let count = args.iter().filter(|k| ctx.store.exists(k)).count();
    RespValue::integer(count as i64)
}

/// TYPE key
pub fn cmd_type(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.key_type(&args[0]) {
        Some(t) => RespValue::simple_string(t),
        None => RespValue::simple_string("none"),
    }
}

/// KEYS pattern
pub fn cmd_keys(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    let pattern = std::str::from_utf8(&args[0]).unwrap_or("*");
    let keys = ctx.store.keys(pattern);
    
    RespValue::array(keys.into_iter().map(RespValue::bulk_string).collect())
}

/// RENAME key newkey
pub fn cmd_rename(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    if ctx.store.rename(&args[0], args[1].clone()) {
        RespValue::simple_string("OK")
    } else {
        RespValue::error("ERR no such key")
    }
}

/// RENAMENX key newkey
pub fn cmd_renamenx(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    if ctx.store.exists(&args[1]) {
        return RespValue::integer(0);
    }
    
    if ctx.store.rename(&args[0], args[1].clone()) {
        RespValue::integer(1)
    } else {
        RespValue::error("ERR no such key")
    }
}

/// EXPIRE key seconds
pub fn cmd_expire(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let seconds = match parse_int(&args[1]) {
        Ok(s) => s,
        Err(e) => return e,
    };
    
    if seconds <= 0 {
        // Negative or zero TTL means delete
        if ctx.store.del(&args[0]) {
            RespValue::integer(1)
        } else {
            RespValue::integer(0)
        }
    } else if ctx.store.expire(&args[0], Duration::from_secs(seconds as u64)) {
        RespValue::integer(1)
    } else {
        RespValue::integer(0)
    }
}

/// EXPIREAT key timestamp
pub fn cmd_expireat(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let timestamp = match parse_int(&args[1]) {
        Ok(t) => t,
        Err(e) => return e,
    };
    
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    
    let diff = timestamp - now;
    
    if diff <= 0 {
        if ctx.store.del(&args[0]) {
            RespValue::integer(1)
        } else {
            RespValue::integer(0)
        }
    } else if ctx.store.expire(&args[0], Duration::from_secs(diff as u64)) {
        RespValue::integer(1)
    } else {
        RespValue::integer(0)
    }
}

/// PEXPIRE key milliseconds
pub fn cmd_pexpire(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let ms = match parse_int(&args[1]) {
        Ok(m) => m,
        Err(e) => return e,
    };
    
    if ms <= 0 {
        if ctx.store.del(&args[0]) {
            RespValue::integer(1)
        } else {
            RespValue::integer(0)
        }
    } else if ctx.store.expire(&args[0], Duration::from_millis(ms as u64)) {
        RespValue::integer(1)
    } else {
        RespValue::integer(0)
    }
}

/// PEXPIREAT key milliseconds-timestamp
pub fn cmd_pexpireat(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let timestamp = match parse_int(&args[1]) {
        Ok(t) => t,
        Err(e) => return e,
    };
    
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    
    let diff = timestamp - now;
    
    if diff <= 0 {
        if ctx.store.del(&args[0]) {
            RespValue::integer(1)
        } else {
            RespValue::integer(0)
        }
    } else if ctx.store.expire(&args[0], Duration::from_millis(diff as u64)) {
        RespValue::integer(1)
    } else {
        RespValue::integer(0)
    }
}

/// TTL key
pub fn cmd_ttl(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    RespValue::integer(ctx.store.ttl(&args[0]))
}

/// PTTL key
pub fn cmd_pttl(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    RespValue::integer(ctx.store.pttl(&args[0]))
}

/// PERSIST key
pub fn cmd_persist(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    if ctx.store.persist(&args[0]) {
        RespValue::integer(1)
    } else {
        RespValue::integer(0)
    }
}

/// DBSIZE
pub fn cmd_dbsize(ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    RespValue::integer(ctx.store.dbsize() as i64)
}

/// FLUSHDB [ASYNC|SYNC]
pub fn cmd_flushdb(ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    ctx.store.flushdb();
    RespValue::simple_string("OK")
}

/// FLUSHALL [ASYNC|SYNC]
pub fn cmd_flushall(ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    ctx.store.flushdb();
    RespValue::simple_string("OK")
}
