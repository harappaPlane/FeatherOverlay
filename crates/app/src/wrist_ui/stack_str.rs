use core::fmt::{self, Write};

/// Fixed-capacity stack string for allocation-free text formatting in UI redraw paths.
pub(super) struct StackStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> Default for StackStr<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> StackStr<N> {
    pub(super) const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    pub(super) fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    pub(super) fn push_str(&mut self, text: &str) {
        let _ = Write::write_str(self, text);
    }

    pub(super) fn push_ascii_uppercase(&mut self, text: &str) {
        for ch in text.chars() {
            let upper = ch.to_ascii_uppercase();
            let mut tmp = [0u8; 4];
            let encoded = upper.encode_utf8(&mut tmp);
            self.push_str(encoded);
        }
    }
}

impl<const N: usize> Write for StackStr<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let Some(end) = self.len.checked_add(bytes.len()) else {
            return Err(fmt::Error);
        };
        if end > N {
            return Err(fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}
