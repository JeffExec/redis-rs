//! Redis Command Handlers
//! 
//! Each command is implemented as a function that takes the store and arguments,
//! returning a RespValue response.

mod strings;
mod lists;
mod sets;
mod hashes;
mod sorted_sets;
mod keys;
mod server;

pub use strings::*;
pub use lists::*;
pub use sets::*;
pub use hashes::*;
pub use sorted_sets::*;
pub use keys::*;
pub use server::*;

use bytes::Bytes;
use std::sync::Arc;

use crate::protocol::RespValue;
use crate::storage::Store;
use crate::pubsub::PubSub;

/// Command execution context
pub struct CommandContext {
    pub store: Arc<Store>,
    pub pubsub: Arc<PubSub>,
    pub client_id: u64,
}

impl CommandContext {
    pub fn new(store: Arc<Store>, pubsub: Arc<PubSub>, client_id: u64) -> Self {
        Self {
            store,
            pubsub,
            client_id,
        }
    }
}

/// Execute a command
pub fn execute_command(
    ctx: &CommandContext,
    command: &str,
    args: &[Bytes],
) -> RespValue {
    match command {
        // String commands
        "GET" => cmd_get(ctx, args),
        "SET" => cmd_set(ctx, args),
        "SETNX" => cmd_setnx(ctx, args),
        "SETEX" => cmd_setex(ctx, args),
        "PSETEX" => cmd_psetex(ctx, args),
        "MGET" => cmd_mget(ctx, args),
        "MSET" => cmd_mset(ctx, args),
        "INCR" => cmd_incr(ctx, args),
        "INCRBY" => cmd_incrby(ctx, args),
        "DECR" => cmd_decr(ctx, args),
        "DECRBY" => cmd_decrby(ctx, args),
        "INCRBYFLOAT" => cmd_incrbyfloat(ctx, args),
        "APPEND" => cmd_append(ctx, args),
        "STRLEN" => cmd_strlen(ctx, args),
        "GETRANGE" => cmd_getrange(ctx, args),
        "SETRANGE" => cmd_setrange(ctx, args),
        "GETSET" => cmd_getset(ctx, args),
        "GETDEL" => cmd_getdel(ctx, args),
        
        // List commands
        "LPUSH" => cmd_lpush(ctx, args),
        "RPUSH" => cmd_rpush(ctx, args),
        "LPOP" => cmd_lpop(ctx, args),
        "RPOP" => cmd_rpop(ctx, args),
        "LRANGE" => cmd_lrange(ctx, args),
        "LLEN" => cmd_llen(ctx, args),
        "LINDEX" => cmd_lindex(ctx, args),
        "LSET" => cmd_lset(ctx, args),
        "LINSERT" => cmd_linsert(ctx, args),
        "LREM" => cmd_lrem(ctx, args),
        "LTRIM" => cmd_ltrim(ctx, args),
        "RPOPLPUSH" => cmd_rpoplpush(ctx, args),
        "LMOVE" => cmd_lmove(ctx, args),
        
        // Set commands
        "SADD" => cmd_sadd(ctx, args),
        "SREM" => cmd_srem(ctx, args),
        "SMEMBERS" => cmd_smembers(ctx, args),
        "SISMEMBER" => cmd_sismember(ctx, args),
        "SCARD" => cmd_scard(ctx, args),
        "SINTER" => cmd_sinter(ctx, args),
        "SINTERSTORE" => cmd_sinterstore(ctx, args),
        "SUNION" => cmd_sunion(ctx, args),
        "SUNIONSTORE" => cmd_sunionstore(ctx, args),
        "SDIFF" => cmd_sdiff(ctx, args),
        "SDIFFSTORE" => cmd_sdiffstore(ctx, args),
        "SRANDMEMBER" => cmd_srandmember(ctx, args),
        "SPOP" => cmd_spop(ctx, args),
        "SMOVE" => cmd_smove(ctx, args),
        
        // Hash commands
        "HSET" => cmd_hset(ctx, args),
        "HGET" => cmd_hget(ctx, args),
        "HMSET" => cmd_hmset(ctx, args),
        "HMGET" => cmd_hmget(ctx, args),
        "HGETALL" => cmd_hgetall(ctx, args),
        "HDEL" => cmd_hdel(ctx, args),
        "HEXISTS" => cmd_hexists(ctx, args),
        "HLEN" => cmd_hlen(ctx, args),
        "HKEYS" => cmd_hkeys(ctx, args),
        "HVALS" => cmd_hvals(ctx, args),
        "HINCRBY" => cmd_hincrby(ctx, args),
        "HINCRBYFLOAT" => cmd_hincrbyfloat(ctx, args),
        "HSETNX" => cmd_hsetnx(ctx, args),
        "HSTRLEN" => cmd_hstrlen(ctx, args),
        
        // Sorted set commands
        "ZADD" => cmd_zadd(ctx, args),
        "ZREM" => cmd_zrem(ctx, args),
        "ZSCORE" => cmd_zscore(ctx, args),
        "ZRANK" => cmd_zrank(ctx, args),
        "ZREVRANK" => cmd_zrevrank(ctx, args),
        "ZRANGE" => cmd_zrange(ctx, args),
        "ZREVRANGE" => cmd_zrevrange(ctx, args),
        "ZRANGEBYSCORE" => cmd_zrangebyscore(ctx, args),
        "ZREVRANGEBYSCORE" => cmd_zrevrangebyscore(ctx, args),
        "ZCARD" => cmd_zcard(ctx, args),
        "ZCOUNT" => cmd_zcount(ctx, args),
        "ZINCRBY" => cmd_zincrby(ctx, args),
        "ZREMRANGEBYRANK" => cmd_zremrangebyrank(ctx, args),
        "ZREMRANGEBYSCORE" => cmd_zremrangebyscore(ctx, args),
        
        // Key commands
        "DEL" => cmd_del(ctx, args),
        "EXISTS" => cmd_exists(ctx, args),
        "TYPE" => cmd_type(ctx, args),
        "KEYS" => cmd_keys(ctx, args),
        "RENAME" => cmd_rename(ctx, args),
        "RENAMENX" => cmd_renamenx(ctx, args),
        "EXPIRE" => cmd_expire(ctx, args),
        "EXPIREAT" => cmd_expireat(ctx, args),
        "PEXPIRE" => cmd_pexpire(ctx, args),
        "PEXPIREAT" => cmd_pexpireat(ctx, args),
        "TTL" => cmd_ttl(ctx, args),
        "PTTL" => cmd_pttl(ctx, args),
        "PERSIST" => cmd_persist(ctx, args),
        "DBSIZE" => cmd_dbsize(ctx, args),
        "FLUSHDB" => cmd_flushdb(ctx, args),
        "FLUSHALL" => cmd_flushall(ctx, args),
        
        // Pub/Sub commands
        "PUBLISH" => cmd_publish(ctx, args),
        "SUBSCRIBE" => cmd_subscribe(ctx, args),
        "UNSUBSCRIBE" => cmd_unsubscribe(ctx, args),
        "PSUBSCRIBE" => cmd_psubscribe(ctx, args),
        "PUNSUBSCRIBE" => cmd_punsubscribe(ctx, args),
        
        // Server commands
        "PING" => cmd_ping(ctx, args),
        "ECHO" => cmd_echo(ctx, args),
        "INFO" => cmd_info(ctx, args),
        "COMMAND" => cmd_command(ctx, args),
        "CLIENT" => cmd_client(ctx, args),
        "CONFIG" => cmd_config(ctx, args),
        "DEBUG" => cmd_debug(ctx, args),
        "TIME" => cmd_time(ctx, args),
        "SAVE" => cmd_save(ctx, args),
        "BGSAVE" => cmd_bgsave(ctx, args),
        "LASTSAVE" => cmd_lastsave(ctx, args),
        "QUIT" => cmd_quit(ctx, args),
        "SELECT" => cmd_select(ctx, args),
        
        _ => RespValue::error(format!("ERR unknown command '{}'", command)),
    }
}

/// Helper to parse an integer argument
pub fn parse_int(arg: &Bytes) -> Result<i64, RespValue> {
    std::str::from_utf8(arg)
        .map_err(|_| RespValue::error("ERR value is not a valid integer"))?
        .parse()
        .map_err(|_| RespValue::error("ERR value is not a valid integer"))
}

/// Helper to parse an unsigned integer argument
pub fn parse_uint(arg: &Bytes) -> Result<usize, RespValue> {
    std::str::from_utf8(arg)
        .map_err(|_| RespValue::error("ERR value is not a valid integer"))?
        .parse()
        .map_err(|_| RespValue::error("ERR value is not a valid integer"))
}

/// Helper to parse a float argument
pub fn parse_float(arg: &Bytes) -> Result<f64, RespValue> {
    let s = std::str::from_utf8(arg)
        .map_err(|_| RespValue::error("ERR value is not a valid float"))?;
    
    // Handle special values
    match s.to_lowercase().as_str() {
        "+inf" | "inf" => Ok(f64::INFINITY),
        "-inf" => Ok(f64::NEG_INFINITY),
        _ => s.parse().map_err(|_| RespValue::error("ERR value is not a valid float")),
    }
}

/// Check argument count
pub fn check_args(args: &[Bytes], min: usize, max: Option<usize>) -> Result<(), RespValue> {
    if args.len() < min {
        return Err(RespValue::error("ERR wrong number of arguments"));
    }
    if let Some(max) = max {
        if args.len() > max {
            return Err(RespValue::error("ERR wrong number of arguments"));
        }
    }
    Ok(())
}

/// Wrong type error
pub fn wrong_type_error() -> RespValue {
    RespValue::error("WRONGTYPE Operation against a key holding the wrong kind of value")
}
