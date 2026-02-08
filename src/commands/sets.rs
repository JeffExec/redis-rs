//! Set command implementations

use bytes::Bytes;

use crate::protocol::RespValue;
use crate::storage::{RedisValue, SetValue};
use super::{CommandContext, check_args, parse_int, wrong_type_error};

/// SADD key member [member ...]
pub fn cmd_sadd(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let key = args[0].clone();
    let members: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_set(&key, true, |set| {
        set.sadd(members)
    }) {
        Ok(added) => RespValue::integer(added as i64),
        Err(e) => RespValue::error(e),
    }
}

/// SREM key member [member ...]
pub fn cmd_srem(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    let members: Vec<Bytes> = args[1..].iter().cloned().collect();
    
    match ctx.store.with_set(&args[0], false, |set| {
        set.srem(members)
    }) {
        Ok(removed) => {
            // Clean up empty sets
            if ctx.store.with_set(&args[0], false, |s| s.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            RespValue::integer(removed as i64)
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// SMEMBERS key
pub fn cmd_smembers(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_set_read(&args[0], |set| {
        set.smembers()
    }) {
        Ok(members) => RespValue::array(members.into_iter().map(RespValue::bulk_string).collect()),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::array(vec![]),
    }
}

/// SISMEMBER key member
pub fn cmd_sismember(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    match ctx.store.with_set_read(&args[0], |set| {
        set.sismember(&args[1])
    }) {
        Ok(true) => RespValue::integer(1),
        Ok(false) => RespValue::integer(0),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// SCARD key
pub fn cmd_scard(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    match ctx.store.with_set_read(&args[0], |set| set.len()) {
        Ok(len) => RespValue::integer(len as i64),
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => RespValue::integer(0),
    }
}

/// Get sets for set operations
fn get_sets(ctx: &CommandContext, keys: &[Bytes]) -> Result<Vec<SetValue>, RespValue> {
    let mut sets = Vec::new();
    
    for key in keys {
        match ctx.store.get(key) {
            Some(RedisValue::Set(s)) => sets.push(s),
            Some(_) => return Err(wrong_type_error()),
            None => sets.push(SetValue::new()),
        }
    }
    
    Ok(sets)
}

/// SINTER key [key ...]
pub fn cmd_sinter(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    match get_sets(ctx, args) {
        Ok(sets) => {
            let result = SetValue::sinter(sets.iter());
            RespValue::array(result.into_iter().map(RespValue::bulk_string).collect())
        }
        Err(e) => e,
    }
}

/// SINTERSTORE destination key [key ...]
pub fn cmd_sinterstore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    match get_sets(ctx, &args[1..]) {
        Ok(sets) => {
            let result = SetValue::sinter(sets.iter());
            let len = result.len();
            
            if result.is_empty() {
                ctx.store.del(&args[0]);
            } else {
                let mut new_set = SetValue::new();
                new_set.sadd(result);
                ctx.store.set(args[0].clone(), RedisValue::Set(new_set), None);
            }
            
            RespValue::integer(len as i64)
        }
        Err(e) => e,
    }
}

/// SUNION key [key ...]
pub fn cmd_sunion(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    match get_sets(ctx, args) {
        Ok(sets) => {
            let result = SetValue::sunion(sets.iter());
            RespValue::array(result.into_iter().map(RespValue::bulk_string).collect())
        }
        Err(e) => e,
    }
}

/// SUNIONSTORE destination key [key ...]
pub fn cmd_sunionstore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    match get_sets(ctx, &args[1..]) {
        Ok(sets) => {
            let result = SetValue::sunion(sets.iter());
            let len = result.len();
            
            if result.is_empty() {
                ctx.store.del(&args[0]);
            } else {
                let mut new_set = SetValue::new();
                new_set.sadd(result);
                ctx.store.set(args[0].clone(), RedisValue::Set(new_set), None);
            }
            
            RespValue::integer(len as i64)
        }
        Err(e) => e,
    }
}

/// SDIFF key [key ...]
pub fn cmd_sdiff(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    match get_sets(ctx, args) {
        Ok(sets) => {
            if sets.is_empty() {
                return RespValue::array(vec![]);
            }
            
            let result = SetValue::sdiff(&sets[0], sets[1..].iter());
            RespValue::array(result.into_iter().map(RespValue::bulk_string).collect())
        }
        Err(e) => e,
    }
}

/// SDIFFSTORE destination key [key ...]
pub fn cmd_sdiffstore(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, None) {
        return e;
    }
    
    match get_sets(ctx, &args[1..]) {
        Ok(sets) => {
            if sets.is_empty() {
                ctx.store.del(&args[0]);
                return RespValue::integer(0);
            }
            
            let result = SetValue::sdiff(&sets[0], sets[1..].iter());
            let len = result.len();
            
            if result.is_empty() {
                ctx.store.del(&args[0]);
            } else {
                let mut new_set = SetValue::new();
                new_set.sadd(result);
                ctx.store.set(args[0].clone(), RedisValue::Set(new_set), None);
            }
            
            RespValue::integer(len as i64)
        }
        Err(e) => e,
    }
}

/// SRANDMEMBER key [count]
pub fn cmd_srandmember(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(2)) {
        return e;
    }
    
    let count = if args.len() > 1 {
        match parse_int(&args[1]) {
            Ok(c) => Some(c),
            Err(e) => return e,
        }
    } else {
        None
    };
    
    match ctx.store.with_set_read(&args[0], |set| {
        if let Some(count) = count {
            let members = set.srandmember(count);
            RespValue::array(members.into_iter().map(RespValue::bulk_string).collect())
        } else {
            let members = set.srandmember(1);
            if let Some(m) = members.into_iter().next() {
                RespValue::bulk_string(m)
            } else {
                RespValue::null_bulk_string()
            }
        }
    }) {
        Ok(resp) => resp,
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => {
            if count.is_some() {
                RespValue::array(vec![])
            } else {
                RespValue::null_bulk_string()
            }
        }
    }
}

/// SPOP key [count]
pub fn cmd_spop(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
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
    
    match ctx.store.with_set(&args[0], false, |set| {
        if let Some(count) = count {
            let members = set.spop(count);
            RespValue::array(members.into_iter().map(RespValue::bulk_string).collect())
        } else {
            let members = set.spop(1);
            if let Some(m) = members.into_iter().next() {
                RespValue::bulk_string(m)
            } else {
                RespValue::null_bulk_string()
            }
        }
    }) {
        Ok(resp) => {
            // Clean up empty sets
            if ctx.store.with_set(&args[0], false, |s| s.is_empty()).unwrap_or(false) {
                ctx.store.del(&args[0]);
            }
            resp
        }
        Err(e) if e.contains("WRONGTYPE") => wrong_type_error(),
        Err(_) => {
            if count.is_some() {
                RespValue::array(vec![])
            } else {
                RespValue::null_bulk_string()
            }
        }
    }
}

/// SMOVE source destination member
pub fn cmd_smove(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 3, Some(3)) {
        return e;
    }
    
    // Remove from source
    let removed = match ctx.store.with_set(&args[0], false, |set| {
        set.srem(vec![args[2].clone()])
    }) {
        Ok(r) => r > 0,
        Err(e) if e.contains("WRONGTYPE") => return wrong_type_error(),
        Err(_) => false,
    };
    
    if !removed {
        return RespValue::integer(0);
    }
    
    // Clean up empty source set
    if ctx.store.with_set(&args[0], false, |s| s.is_empty()).unwrap_or(false) {
        ctx.store.del(&args[0]);
    }
    
    // Add to destination
    match ctx.store.with_set(&args[1], true, |set| {
        set.sadd(vec![args[2].clone()]);
    }) {
        Ok(()) => RespValue::integer(1),
        Err(e) => RespValue::error(e),
    }
}
