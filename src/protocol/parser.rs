//! RESP Protocol Parser
//! 
//! Implements a streaming parser for the Redis serialization protocol.
//! Handles incremental parsing of data as it arrives from the network.

use bytes::{Buf, BytesMut};
use thiserror::Error;
use super::RespValue;

/// Parser errors
#[derive(Debug, Error)]
pub enum ParseError {
    #[error("Incomplete data, need more bytes")]
    Incomplete,
    #[error("Invalid protocol: {0}")]
    InvalidProtocol(String),
    #[error("Invalid integer: {0}")]
    InvalidInteger(String),
    #[error("Invalid UTF-8: {0}")]
    InvalidUtf8(#[from] std::str::Utf8Error),
    #[error("Buffer overflow: message too large")]
    BufferOverflow,
}

/// RESP protocol parser with streaming support
pub struct RespParser {
    /// Maximum allowed message size (default 512MB like Redis)
    max_size: usize,
}

impl Default for RespParser {
    fn default() -> Self {
        Self::new()
    }
}

impl RespParser {
    /// Create a new parser with default settings
    pub fn new() -> Self {
        Self {
            max_size: 512 * 1024 * 1024, // 512MB
        }
    }

    /// Set maximum message size
    pub fn with_max_size(mut self, size: usize) -> Self {
        self.max_size = size;
        self
    }

    /// Parse a RESP value from the buffer
    /// Returns the parsed value and advances the buffer cursor
    pub fn parse(&self, buf: &mut BytesMut) -> Result<Option<RespValue>, ParseError> {
        if buf.is_empty() {
            return Ok(None);
        }

        // Check for inline commands (simple text commands without RESP encoding)
        if buf[0] != b'+' && buf[0] != b'-' && buf[0] != b':' && buf[0] != b'$' && buf[0] != b'*' {
            return self.parse_inline(buf);
        }

        match self.parse_value(buf) {
            Ok(value) => Ok(Some(value)),
            Err(ParseError::Incomplete) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Parse an inline command (space-separated, no RESP encoding)
    fn parse_inline(&self, buf: &mut BytesMut) -> Result<Option<RespValue>, ParseError> {
        if let Some(pos) = find_crlf(buf) {
            let line = &buf[..pos];
            let line_str = std::str::from_utf8(line)?;
            
            // Split by spaces and create array of bulk strings
            let parts: Vec<RespValue> = line_str
                .split_whitespace()
                .map(|s| RespValue::bulk_string(s.as_bytes().to_vec()))
                .collect();

            buf.advance(pos + 2); // Skip CRLF

            if parts.is_empty() {
                return Ok(None);
            }

            Ok(Some(RespValue::Array(Some(parts))))
        } else {
            Ok(None)
        }
    }

    /// Parse a single RESP value
    fn parse_value(&self, buf: &mut BytesMut) -> Result<RespValue, ParseError> {
        if buf.is_empty() {
            return Err(ParseError::Incomplete);
        }

        let type_byte = buf[0];
        buf.advance(1);

        match type_byte {
            b'+' => self.parse_simple_string(buf),
            b'-' => self.parse_error(buf),
            b':' => self.parse_integer(buf),
            b'$' => self.parse_bulk_string(buf),
            b'*' => self.parse_array(buf),
            _ => Err(ParseError::InvalidProtocol(format!(
                "Unknown type byte: {}",
                type_byte as char
            ))),
        }
    }

    /// Parse a simple string (+OK\r\n)
    fn parse_simple_string(&self, buf: &mut BytesMut) -> Result<RespValue, ParseError> {
        let line = self.read_line(buf)?;
        Ok(RespValue::SimpleString(line))
    }

    /// Parse an error (-ERR message\r\n)
    fn parse_error(&self, buf: &mut BytesMut) -> Result<RespValue, ParseError> {
        let line = self.read_line(buf)?;
        Ok(RespValue::Error(line))
    }

    /// Parse an integer (:1000\r\n)
    fn parse_integer(&self, buf: &mut BytesMut) -> Result<RespValue, ParseError> {
        let line = self.read_line(buf)?;
        let value = line
            .parse::<i64>()
            .map_err(|_| ParseError::InvalidInteger(line.clone()))?;
        Ok(RespValue::Integer(value))
    }

    /// Parse a bulk string ($6\r\nfoobar\r\n)
    fn parse_bulk_string(&self, buf: &mut BytesMut) -> Result<RespValue, ParseError> {
        let len_str = self.read_line(buf)?;
        let len: i64 = len_str
            .parse()
            .map_err(|_| ParseError::InvalidInteger(len_str))?;

        // Null bulk string
        if len < 0 {
            return Ok(RespValue::BulkString(None));
        }

        let len = len as usize;

        // Check for buffer overflow
        if len > self.max_size {
            return Err(ParseError::BufferOverflow);
        }

        // Check if we have enough data
        if buf.len() < len + 2 {
            return Err(ParseError::Incomplete);
        }

        // Read the data
        let data = buf.split_to(len).freeze();
        
        // Skip CRLF
        if buf.len() < 2 {
            return Err(ParseError::Incomplete);
        }
        buf.advance(2);

        Ok(RespValue::BulkString(Some(data)))
    }

    /// Parse an array (*2\r\n$3\r\nfoo\r\n$3\r\nbar\r\n)
    fn parse_array(&self, buf: &mut BytesMut) -> Result<RespValue, ParseError> {
        let len_str = self.read_line(buf)?;
        let len: i64 = len_str
            .parse()
            .map_err(|_| ParseError::InvalidInteger(len_str))?;

        // Null array
        if len < 0 {
            return Ok(RespValue::Array(None));
        }

        let len = len as usize;
        let mut items = Vec::with_capacity(len);

        for _ in 0..len {
            items.push(self.parse_value(buf)?);
        }

        Ok(RespValue::Array(Some(items)))
    }

    /// Read a line ending with CRLF
    fn read_line(&self, buf: &mut BytesMut) -> Result<String, ParseError> {
        if let Some(pos) = find_crlf(buf) {
            let line = &buf[..pos];
            let result = std::str::from_utf8(line)?.to_string();
            buf.advance(pos + 2); // Skip CRLF
            Ok(result)
        } else {
            Err(ParseError::Incomplete)
        }
    }
}

/// Find CRLF in buffer, returns position of CR
fn find_crlf(buf: &[u8]) -> Option<usize> {
    for i in 0..buf.len().saturating_sub(1) {
        if buf[i] == b'\r' && buf[i + 1] == b'\n' {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_string() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("+OK\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        assert_eq!(result, RespValue::SimpleString("OK".to_string()));
    }

    #[test]
    fn test_parse_error() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("-ERR unknown command\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        assert_eq!(result, RespValue::Error("ERR unknown command".to_string()));
    }

    #[test]
    fn test_parse_integer() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from(":1000\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        assert_eq!(result, RespValue::Integer(1000));
    }

    #[test]
    fn test_parse_negative_integer() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from(":-42\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        assert_eq!(result, RespValue::Integer(-42));
    }

    #[test]
    fn test_parse_bulk_string() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("$6\r\nfoobar\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        assert_eq!(result.as_str(), Some("foobar"));
    }

    #[test]
    fn test_parse_null_bulk_string() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("$-1\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        assert!(result.is_null());
    }

    #[test]
    fn test_parse_array() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("*2\r\n$3\r\nfoo\r\n$3\r\nbar\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        
        if let RespValue::Array(Some(arr)) = result {
            assert_eq!(arr.len(), 2);
            assert_eq!(arr[0].as_str(), Some("foo"));
            assert_eq!(arr[1].as_str(), Some("bar"));
        } else {
            panic!("Expected array");
        }
    }

    #[test]
    fn test_parse_nested_array() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("*2\r\n*2\r\n$1\r\na\r\n$1\r\nb\r\n*1\r\n$1\r\nc\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        
        if let RespValue::Array(Some(arr)) = result {
            assert_eq!(arr.len(), 2);
        } else {
            panic!("Expected array");
        }
    }

    #[test]
    fn test_parse_inline_command() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("SET key value\r\n");
        let result = parser.parse(&mut buf).unwrap().unwrap();
        
        assert_eq!(result.command_name(), Some("SET".to_string()));
        assert_eq!(result.command_args().len(), 2);
    }

    #[test]
    fn test_incomplete_data() {
        let parser = RespParser::new();
        let mut buf = BytesMut::from("$6\r\nfoo");
        let result = parser.parse(&mut buf).unwrap();
        assert!(result.is_none());
    }
}
