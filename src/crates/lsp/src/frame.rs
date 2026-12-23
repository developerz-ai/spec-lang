//! Messages behind a header that says how many bytes they are.

use std::io::{self, BufRead, Write};

const LENGTH: &str = "content-length:";

pub(crate) struct Messages<R>(pub(crate) R);

impl<R: BufRead> Messages<R> {
    /// The next message; `None` at the end, or where no message can be told from the next.
    fn read(&mut self) -> io::Result<Option<String>> {
        let mut length = None;
        loop {
            let mut line = String::new();
            if self.0.read_line(&mut line)? == 0 {
                return Ok(None);
            }
            let line = line.trim().to_ascii_lowercase();
            if let Some(n) = line.strip_prefix(LENGTH) {
                length = n.trim().parse::<usize>().ok();
            } else if line.is_empty() && length.is_some() {
                break;
            }
        }
        let mut bytes = vec![0; length.unwrap_or(0)];
        self.0.read_exact(&mut bytes)?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }
}

impl<R: BufRead> Iterator for Messages<R> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        self.read().ok().flatten()
    }
}

pub(crate) fn write(out: &mut impl Write, message: &str) -> io::Result<()> {
    write!(out, "Content-Length: {}\r\n\r\n{message}", message.len())?;
    out.flush()
}
