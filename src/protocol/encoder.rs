//! RESP Protocol Encoder
//! 
//! Encodes RespValue types into the wire format for sending to clients.

use bytes::{BufMut, BytesMut};
use super::RespValue;

/// RESP protocol encoder
pub struct RespEncoder;

impl RespEncoder {
    /// Encode a RESP value into the buffer
    pub fn encode(value: &RespValue, buf: &mut BytesMut) {
        match value {
            RespValue::SimpleString(s) => {
                buf.put_u8(b'+');
                buf.put_slice(s.as_bytes());
                buf.put_slice(b"\r\n");
            }
            RespValue::Error(s) => {
                buf.put_u8(b'-');
                buf.put_slice(s.as_bytes());
                buf.put_slice(b"\r\n");
            }
            RespValue::Integer(i) => {
                buf.put_u8(b':');
                buf.put_slice(i.to_string().as_bytes());
                buf.put_slice(b"\r\n");
            }
            RespValue::BulkString(None) | RespValue::Null => {
                buf.put_slice(b"$-1\r\n");
            }
            RespValue::BulkString(Some(data)) => {
                buf.put_u8(b'$');
                buf.put_slice(data.len().to_string().as_bytes());
                buf.put_slice(b"\r\n");
                buf.put_slice(data);
                buf.put_slice(b"\r\n");
            }
            RespValue::Array(None) => {
                buf.put_slice(b"*-1\r\n");
            }
            RespValue::Array(Some(items)) => {
                buf.put_u8(b'*');
                buf.put_slice(items.len().to_string().as_bytes());
                buf.put_slice(b"\r\n");
                for item in items {
                    Self::encode(item, buf);
                }
            }
        }
    }

    /// Encode a RESP value to a new BytesMut
    pub fn encode_to_bytes(value: &RespValue) -> BytesMut {
        let mut buf = BytesMut::with_capacity(256);
        Self::encode(value, &mut buf);
        buf
    }

    /// Encode a simple OK response
    pub fn ok() -> BytesMut {
        Self::encode_to_bytes(&RespValue::simple_string("OK"))
    }

    /// Encode a simple PONG response
    pub fn pong() -> BytesMut {
        Self::encode_to_bytes(&RespValue::simple_string("PONG"))
    }

    /// Encode a null bulk string
    pub fn null() -> BytesMut {
        Self::encode_to_bytes(&RespValue::null_bulk_string())
    }

    /// Encode an integer
    pub fn integer(i: i64) -> BytesMut {
        Self::encode_to_bytes(&RespValue::integer(i))
    }

    /// Encode an error
    pub fn error(msg: &str) -> BytesMut {
        Self::encode_to_bytes(&RespValue::error(msg))
    }

    /// Encode a bulk string
    pub fn bulk_string(s: &[u8]) -> BytesMut {
        Self::encode_to_bytes(&RespValue::bulk_string(s.to_vec()))
    }

    /// Encode an array of bulk strings
    pub fn string_array(items: &[&str]) -> BytesMut {
        let arr: Vec<RespValue> = items
            .iter()
            .map(|s| RespValue::bulk_string(s.as_bytes().to_vec()))
            .collect();
        Self::encode_to_bytes(&RespValue::array(arr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_simple_string() {
        let value = RespValue::simple_string("OK");
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"+OK\r\n");
    }

    #[test]
    fn test_encode_error() {
        let value = RespValue::error("ERR unknown");
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"-ERR unknown\r\n");
    }

    #[test]
    fn test_encode_integer() {
        let value = RespValue::integer(42);
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b":42\r\n");
    }

    #[test]
    fn test_encode_negative_integer() {
        let value = RespValue::integer(-100);
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b":-100\r\n");
    }

    #[test]
    fn test_encode_bulk_string() {
        let value = RespValue::bulk_string("hello");
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"$5\r\nhello\r\n");
    }

    #[test]
    fn test_encode_null_bulk_string() {
        let value = RespValue::null_bulk_string();
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"$-1\r\n");
    }

    #[test]
    fn test_encode_array() {
        let value = RespValue::array(vec![
            RespValue::bulk_string("foo"),
            RespValue::bulk_string("bar"),
        ]);
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"*2\r\n$3\r\nfoo\r\n$3\r\nbar\r\n");
    }

    #[test]
    fn test_encode_empty_array() {
        let value = RespValue::array(vec![]);
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"*0\r\n");
    }

    #[test]
    fn test_encode_null_array() {
        let value = RespValue::null_array();
        let encoded = RespEncoder::encode_to_bytes(&value);
        assert_eq!(&encoded[..], b"*-1\r\n");
    }

    #[test]
    fn test_roundtrip() {
        use crate::protocol::RespParser;
        
        let original = RespValue::array(vec![
            RespValue::bulk_string("SET"),
            RespValue::bulk_string("key"),
            RespValue::bulk_string("value"),
        ]);
        
        let encoded = RespEncoder::encode_to_bytes(&original);
        let parser = RespParser::new();
        let mut buf = encoded;
        let decoded = parser.parse(&mut buf).unwrap().unwrap();
        
        assert_eq!(original, decoded);
    }
}
