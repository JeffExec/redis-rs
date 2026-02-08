//! RESP (Redis Serialization Protocol) implementation
//! 
//! RESP is a simple text protocol that Redis uses for client-server communication.
//! It supports multiple data types: Simple Strings, Errors, Integers, Bulk Strings, and Arrays.

mod parser;
mod encoder;

pub use parser::{RespParser, ParseError};
pub use encoder::RespEncoder;

use bytes::Bytes;

/// RESP data types as defined in the Redis protocol specification
#[derive(Debug, Clone, PartialEq)]
pub enum RespValue {
    /// Simple Strings: +OK\r\n
    SimpleString(String),
    /// Errors: -ERR message\r\n
    Error(String),
    /// Integers: :1000\r\n
    Integer(i64),
    /// Bulk Strings: $6\r\nfoobar\r\n (or $-1\r\n for null)
    BulkString(Option<Bytes>),
    /// Arrays: *2\r\n$3\r\nfoo\r\n$3\r\nbar\r\n (or *-1\r\n for null)
    Array(Option<Vec<RespValue>>),
    /// Null value (RESP3)
    Null,
}

impl RespValue {
    /// Create a simple string response
    pub fn simple_string(s: impl Into<String>) -> Self {
        RespValue::SimpleString(s.into())
    }

    /// Create an error response
    pub fn error(s: impl Into<String>) -> Self {
        RespValue::Error(s.into())
    }

    /// Create an integer response
    pub fn integer(i: i64) -> Self {
        RespValue::Integer(i)
    }

    /// Create a bulk string response
    pub fn bulk_string(s: impl Into<Bytes>) -> Self {
        RespValue::BulkString(Some(s.into()))
    }

    /// Create a null bulk string
    pub fn null_bulk_string() -> Self {
        RespValue::BulkString(None)
    }

    /// Create an array response
    pub fn array(items: Vec<RespValue>) -> Self {
        RespValue::Array(Some(items))
    }

    /// Create a null array
    pub fn null_array() -> Self {
        RespValue::Array(None)
    }

    /// Convert to bulk string bytes if applicable
    pub fn as_bytes(&self) -> Option<&Bytes> {
        match self {
            RespValue::BulkString(Some(b)) => Some(b),
            _ => None,
        }
    }

    /// Convert to string if applicable
    pub fn as_str(&self) -> Option<&str> {
        match self {
            RespValue::SimpleString(s) => Some(s),
            RespValue::BulkString(Some(b)) => std::str::from_utf8(b).ok(),
            _ => None,
        }
    }

    /// Convert to integer if applicable
    pub fn as_integer(&self) -> Option<i64> {
        match self {
            RespValue::Integer(i) => Some(*i),
            _ => None,
        }
    }

    /// Check if this is a null value
    pub fn is_null(&self) -> bool {
        matches!(self, RespValue::Null | RespValue::BulkString(None) | RespValue::Array(None))
    }

    /// Get the command name (first element if array of bulk strings)
    pub fn command_name(&self) -> Option<String> {
        if let RespValue::Array(Some(arr)) = self {
            if let Some(RespValue::BulkString(Some(bytes))) = arr.first() {
                return std::str::from_utf8(bytes).ok().map(|s| s.to_uppercase());
            }
        }
        None
    }

    /// Get command arguments (all elements after the first)
    pub fn command_args(&self) -> Vec<Bytes> {
        if let RespValue::Array(Some(arr)) = self {
            arr.iter()
                .skip(1)
                .filter_map(|v| {
                    if let RespValue::BulkString(Some(b)) = v {
                        Some(b.clone())
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            Vec::new()
        }
    }
}

impl From<&str> for RespValue {
    fn from(s: &str) -> Self {
        RespValue::bulk_string(Bytes::copy_from_slice(s.as_bytes()))
    }
}

impl From<String> for RespValue {
    fn from(s: String) -> Self {
        RespValue::bulk_string(Bytes::from(s))
    }
}

impl From<i64> for RespValue {
    fn from(i: i64) -> Self {
        RespValue::integer(i)
    }
}

impl From<Vec<RespValue>> for RespValue {
    fn from(arr: Vec<RespValue>) -> Self {
        RespValue::array(arr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resp_value_creation() {
        let simple = RespValue::simple_string("OK");
        assert_eq!(simple.as_str(), Some("OK"));

        let error = RespValue::error("ERR unknown command");
        assert!(matches!(error, RespValue::Error(_)));

        let int = RespValue::integer(42);
        assert_eq!(int.as_integer(), Some(42));

        let bulk = RespValue::bulk_string("hello");
        assert_eq!(bulk.as_str(), Some("hello"));

        let null = RespValue::null_bulk_string();
        assert!(null.is_null());
    }

    #[test]
    fn test_command_extraction() {
        let cmd = RespValue::array(vec![
            RespValue::bulk_string("SET"),
            RespValue::bulk_string("key"),
            RespValue::bulk_string("value"),
        ]);

        assert_eq!(cmd.command_name(), Some("SET".to_string()));
        assert_eq!(cmd.command_args().len(), 2);
    }
}
