//! Splitting a byte stream into complete lines, keeping a partial line until
//! the rest of it arrives. Used for SSE from cloud providers and for
//! forwarding NDJSON over Tauri IPC.

#[derive(Default)]
pub struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    /// Add a chunk and return the complete, non-empty, trimmed lines it
    /// finished.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(chunk);
        let Some(last) = self.buf.iter().rposition(|b| *b == b'\n') else { return Vec::new() };
        let done: Vec<u8> = self.buf.drain(..=last).collect();
        String::from_utf8_lossy(&done).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
    }

    /// Whatever is left once the stream ends.
    pub fn finish(&mut self) -> Option<String> {
        let rest = String::from_utf8_lossy(&std::mem::take(&mut self.buf)).trim().to_string();
        (!rest.is_empty()).then_some(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_across_chunks() {
        let mut b = LineBuffer::default();
        assert!(b.push(b"{\"a\"").is_empty());
        assert_eq!(b.push(b":1}\r\n\n{\"b\":2}\n{\"c\""), vec!["{\"a\":1}", "{\"b\":2}"]);
        assert_eq!(b.finish().as_deref(), Some("{\"c\""));
        // A multi-byte character split across chunks survives.
        assert_eq!(b.push(&"é\n".as_bytes()[..1]).len(), 0);
        assert_eq!(b.push(&"é\n".as_bytes()[1..]), vec!["é"]);
    }
}
