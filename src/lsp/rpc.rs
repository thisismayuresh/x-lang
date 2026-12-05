//! JSON-RPC 2.0 framing over a byte stream — the LSP base protocol's
//! `Content-Length: N\r\n\r\n<body>` headers.

use std::io::{BufRead, Write};

use super::json::{self, Json};

/// Read one framed message.
///
/// Returns `Ok(None)` at end of stream, `Err` on a malformed frame or
/// payload.
pub fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<Json>, String> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if read == 0 {
            // EOF before any header: clean shutdown of the pipe.
            if content_length.is_none() {
                return Ok(None);
            }
            return Err("stream ended mid-header".to_string());
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = Some(
                    value
                        .trim()
                        .parse::<usize>()
                        .map_err(|_| format!("bad Content-Length {value:?}"))?,
                );
            }
        }
    }
    let Some(length) = content_length else {
        return Err("missing Content-Length header".to_string());
    };
    let mut body = vec![0u8; length];
    reader
        .read_exact(&mut body)
        .map_err(|e| format!("short read: {e}"))?;
    let text = String::from_utf8(body).map_err(|_| "message body is not UTF-8".to_string())?;
    json::parse(&text).map(Some)
}

/// Write one framed message and flush.
///
/// # Errors
///
/// Propagates stream failures from the underlying writer.
pub fn write_message<W: Write>(writer: &mut W, message: &Json) -> Result<(), String> {
    let body = message.write();
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body).map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn reads_and_writes_a_frame() {
        let mut writer = Vec::new();
        let message = Json::obj(vec![("jsonrpc", Json::Str("2.0".into()))]);
        write_message(&mut writer, &message).expect("writes");
        assert!(
            writer
                .windows("Content-Length: ".len())
                .any(|window| window == b"Content-Length: ")
        );

        let mut reader = Cursor::new(writer);
        let read = read_message(&mut reader)
            .expect("reads")
            .expect("a message");
        assert_eq!(read, message);
    }

    #[test]
    fn eof_yields_none() {
        let mut reader = Cursor::new(Vec::new());
        assert_eq!(read_message(&mut reader).expect("reads"), None);
    }
}
