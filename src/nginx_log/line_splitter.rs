/// Splits chunks of bytes into lines, each one with its ending newline,
/// the last one possibly without
#[derive(Debug, Default)]
pub struct LineSplitter {
    carry: Vec<u8>, // start of a line, waiting for the next chunk
}

impl LineSplitter {
    /// Call `f` on each line completed by this chunk
    pub fn feed(&mut self, chunk: &[u8], mut f: impl FnMut(&[u8])) {
        let mut start = 0;
        if !self.carry.is_empty() {
            let Some(i) = memchr::memchr(b'\n', chunk) else {
                self.carry.extend_from_slice(chunk);
                return;
            };
            self.carry.extend_from_slice(&chunk[..=i]);
            f(&self.carry);
            self.carry.clear();
            start = i + 1;
        }
        while let Some(i) = memchr::memchr(b'\n', &chunk[start..]) {
            let end = start + i + 1;
            f(&chunk[start..end]);
            start = end;
        }
        self.carry.extend_from_slice(&chunk[start..]);
    }
    /// Call `f` on the remaining line, if any
    pub fn finish(&mut self, mut f: impl FnMut(&[u8])) {
        if !self.carry.is_empty() {
            f(&self.carry);
            self.carry.clear();
        }
    }
}

#[cfg(test)]
mod line_splitter_tests {
    use super::*;

    #[test]
    fn split_lines_across_chunks() {
        let texts: &[&[u8]] = &[
            b"",
            b"\n",
            b"a\nbc\n",
            b"a\nbc\nlast line without newline",
            b"\n\nempty lines\n\n",
            b"one line much longer than the chunks\nx\n",
        ];
        for text in texts {
            let expected: Vec<&[u8]> = text.split_inclusive(|&b| b == b'\n').collect();
            for chunk_size in 1..=text.len() + 1 {
                let mut lines: Vec<Vec<u8>> = Vec::new();
                let mut splitter = LineSplitter::default();
                for chunk in text.chunks(chunk_size) {
                    splitter.feed(chunk, |l| lines.push(l.to_vec()));
                }
                splitter.finish(|l| lines.push(l.to_vec()));
                assert_eq!(lines, expected, "text {text:?}, chunk size {chunk_size}");
            }
        }
    }
}
