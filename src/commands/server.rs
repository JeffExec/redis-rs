//! Server command implementations

use bytes::Bytes;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::protocol::RespValue;
use super::{CommandContext, check_args};

/// PING [message]
pub fn cmd_ping(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if args.is_empty() {
        RespValue::simple_string("PONG")
    } else {
        RespValue::bulk_string(args[0].clone())
    }
}

/// ECHO message
pub fn cmd_echo(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    RespValue::bulk_string(args[0].clone())
}

/// INFO [section]
pub fn cmd_info(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    let section = args.first()
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(|s| s.to_lowercase());
    
    let mut info = String::new();
    
    let include_all = section.is_none();
    let section = section.as_deref();
    
    // Server section
    if include_all || section == Some("server") {
        info.push_str("# Server\r\n");
        info.push_str("redis_version:7.0.0-redis-rs\r\n");
        info.push_str("redis_git_sha1:00000000\r\n");
        info.push_str("redis_git_dirty:0\r\n");
        info.push_str("redis_build_id:redis-rs\r\n");
        info.push_str("redis_mode:standalone\r\n");
        info.push_str("os:Linux\r\n");
        info.push_str("arch_bits:64\r\n");
        info.push_str(&format!("process_id:{}\r\n", std::process::id()));
        info.push_str("tcp_port:6379\r\n");
        info.push_str("\r\n");
    }
    
    // Keyspace section
    if include_all || section == Some("keyspace") {
        info.push_str("# Keyspace\r\n");
        let dbsize = ctx.store.dbsize();
        if dbsize > 0 {
            info.push_str(&format!("db0:keys={},expires=0,avg_ttl=0\r\n", dbsize));
        }
        info.push_str("\r\n");
    }
    
    // Memory section
    if include_all || section == Some("memory") {
        info.push_str("# Memory\r\n");
        info.push_str("used_memory:0\r\n");
        info.push_str("used_memory_human:0B\r\n");
        info.push_str("used_memory_rss:0\r\n");
        info.push_str("used_memory_rss_human:0B\r\n");
        info.push_str("\r\n");
    }
    
    // Stats section
    if include_all || section == Some("stats") {
        info.push_str("# Stats\r\n");
        info.push_str("total_connections_received:0\r\n");
        info.push_str("total_commands_processed:0\r\n");
        info.push_str("instantaneous_ops_per_sec:0\r\n");
        info.push_str("\r\n");
    }
    
    // Replication section
    if include_all || section == Some("replication") {
        info.push_str("# Replication\r\n");
        info.push_str("role:master\r\n");
        info.push_str("connected_slaves:0\r\n");
        info.push_str("\r\n");
    }
    
    RespValue::bulk_string(info)
}

/// COMMAND
pub fn cmd_command(_ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    // Return a simplified command list
    RespValue::array(vec![])
}

/// CLIENT subcommand [arguments]
pub fn cmd_client(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if args.is_empty() {
        return RespValue::error("ERR wrong number of arguments for 'client' command");
    }
    
    let subcommand = std::str::from_utf8(&args[0]).unwrap_or("").to_uppercase();
    
    match subcommand.as_str() {
        "ID" => RespValue::integer(ctx.client_id as i64),
        "SETNAME" => RespValue::simple_string("OK"),
        "GETNAME" => RespValue::null_bulk_string(),
        "LIST" => RespValue::bulk_string(format!("id={} addr=127.0.0.1:0 fd=0 name= age=0 idle=0 flags=N db=0 sub=0 psub=0 multi=-1 qbuf=0 qbuf-free=0 obl=0 oll=0 omem=0 events=r cmd=client\n", ctx.client_id)),
        "INFO" => RespValue::bulk_string(format!("id={}\naddr=127.0.0.1:0\nname=\ndb=0\n", ctx.client_id)),
        "REPLY" => RespValue::simple_string("OK"),
        _ => RespValue::error(format!("ERR Unknown subcommand or wrong number of arguments for '{}'", subcommand)),
    }
}

/// CONFIG subcommand [arguments]
pub fn cmd_config(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if args.is_empty() {
        return RespValue::error("ERR wrong number of arguments for 'config' command");
    }
    
    let subcommand = std::str::from_utf8(&args[0]).unwrap_or("").to_uppercase();
    
    match subcommand.as_str() {
        "GET" => {
            // Return empty for now
            RespValue::array(vec![])
        }
        "SET" => RespValue::simple_string("OK"),
        "RESETSTAT" => RespValue::simple_string("OK"),
        "REWRITE" => RespValue::simple_string("OK"),
        _ => RespValue::error(format!("ERR Unknown subcommand or wrong number of arguments for '{}'", subcommand)),
    }
}

/// DEBUG subcommand [arguments]
pub fn cmd_debug(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if args.is_empty() {
        return RespValue::error("ERR wrong number of arguments for 'debug' command");
    }
    
    let subcommand = std::str::from_utf8(&args[0]).unwrap_or("").to_uppercase();
    
    match subcommand.as_str() {
        "SLEEP" => {
            if args.len() < 2 {
                return RespValue::error("ERR wrong number of arguments for 'debug sleep' command");
            }
            if let Ok(secs) = std::str::from_utf8(&args[1]).unwrap_or("0").parse::<f64>() {
                std::thread::sleep(std::time::Duration::from_secs_f64(secs));
            }
            RespValue::simple_string("OK")
        }
        _ => RespValue::simple_string("OK"),
    }
}

/// TIME
pub fn cmd_time(_ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap();
    
    let secs = now.as_secs().to_string();
    let micros = (now.as_micros() % 1_000_000).to_string();
    
    RespValue::array(vec![
        RespValue::bulk_string(secs),
        RespValue::bulk_string(micros),
    ])
}

/// SAVE (synchronous RDB save - simplified)
pub fn cmd_save(_ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    // In a full implementation, this would trigger RDB persistence
    RespValue::simple_string("OK")
}

/// BGSAVE (background RDB save - simplified)
pub fn cmd_bgsave(_ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    // In a full implementation, this would trigger background RDB persistence
    RespValue::simple_string("Background saving started")
}

/// LASTSAVE
pub fn cmd_lastsave(_ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    RespValue::integer(now as i64)
}

/// QUIT
pub fn cmd_quit(_ctx: &CommandContext, _args: &[Bytes]) -> RespValue {
    RespValue::simple_string("OK")
}

/// SELECT db
pub fn cmd_select(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, Some(1)) {
        return e;
    }
    
    // We only support db 0 for now
    let db = std::str::from_utf8(&args[0]).unwrap_or("").parse::<i32>().unwrap_or(-1);
    
    if db == 0 {
        RespValue::simple_string("OK")
    } else {
        RespValue::error("ERR SELECT is not supported. Only db 0 is available.")
    }
}

/// PUBLISH channel message
pub fn cmd_publish(ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 2, Some(2)) {
        return e;
    }
    
    let channel = std::str::from_utf8(&args[0]).unwrap_or("");
    let count = ctx.pubsub.publish(channel, args[1].clone());
    
    RespValue::integer(count as i64)
}

/// SUBSCRIBE channel [channel ...]
pub fn cmd_subscribe(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    // This is handled specially by the server to set up subscription state
    // Return subscription confirmation messages
    let mut responses = Vec::new();
    for (i, channel) in args.iter().enumerate() {
        responses.push(RespValue::array(vec![
            RespValue::bulk_string("subscribe"),
            RespValue::bulk_string(channel.clone()),
            RespValue::integer((i + 1) as i64),
        ]));
    }
    
    RespValue::array(responses)
}

/// UNSUBSCRIBE [channel ...]
pub fn cmd_unsubscribe(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    // This is handled specially by the server
    if args.is_empty() {
        RespValue::array(vec![
            RespValue::bulk_string("unsubscribe"),
            RespValue::null_bulk_string(),
            RespValue::integer(0),
        ])
    } else {
        let mut responses = Vec::new();
        for (i, channel) in args.iter().enumerate() {
            responses.push(RespValue::array(vec![
                RespValue::bulk_string("unsubscribe"),
                RespValue::bulk_string(channel.clone()),
                RespValue::integer((args.len() - i - 1) as i64),
            ]));
        }
        RespValue::array(responses)
    }
}

/// PSUBSCRIBE pattern [pattern ...]
pub fn cmd_psubscribe(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if let Err(e) = check_args(args, 1, None) {
        return e;
    }
    
    let mut responses = Vec::new();
    for (i, pattern) in args.iter().enumerate() {
        responses.push(RespValue::array(vec![
            RespValue::bulk_string("psubscribe"),
            RespValue::bulk_string(pattern.clone()),
            RespValue::integer((i + 1) as i64),
        ]));
    }
    
    RespValue::array(responses)
}

/// PUNSUBSCRIBE [pattern ...]
pub fn cmd_punsubscribe(_ctx: &CommandContext, args: &[Bytes]) -> RespValue {
    if args.is_empty() {
        RespValue::array(vec![
            RespValue::bulk_string("punsubscribe"),
            RespValue::null_bulk_string(),
            RespValue::integer(0),
        ])
    } else {
        let mut responses = Vec::new();
        for (i, pattern) in args.iter().enumerate() {
            responses.push(RespValue::array(vec![
                RespValue::bulk_string("punsubscribe"),
                RespValue::bulk_string(pattern.clone()),
                RespValue::integer((args.len() - i - 1) as i64),
            ]));
        }
        RespValue::array(responses)
    }
}
