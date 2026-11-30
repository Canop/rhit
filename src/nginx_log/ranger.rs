use {
    crate::*,
};

/// Cuts a string into consecutive parts separated by ASCII delimiters.
///
/// As an ASCII byte is never part of a multi-byte UTF-8 char, the
/// positions of the delimiters are always char boundaries.
pub struct Ranger<'s> {
    s: &'s str,
    pos: usize, // just after the last consumed delimiter
}
impl<'s> Ranger<'s> {
    pub fn new(s: &'s str) -> Self {
        Self { s, pos: 0 }
    }
    /// Find a byte expected to be far: faster with memchr
    fn find_far(&self, from: usize, b: u8) -> Result<usize, ParseLogError> {
        memchr::memchr(b, &self.s.as_bytes()[from..])
            .map(|i| from + i)
            .ok_or(ParseLogError::CharNotFound(b as char))
    }
    /// Find a byte expected within a few bytes: faster with a plain loop
    fn find_near(&self, from: usize, b: u8) -> Result<usize, ParseLogError> {
        self.s.as_bytes()[from..].iter().position(|&c| c == b)
            .map(|i| from + i)
            .ok_or(ParseLogError::CharNotFound(b as char))
    }
    /// Return the part up to the next `end`, and consume it
    pub fn until(&mut self, end: u8) -> Result<&'s str, ParseLogError> {
        let e = self.find_near(self.pos, end)?;
        let part = &self.s[self.pos..e];
        self.pos = e + 1;
        Ok(part)
    }
    /// Return the part between the next `start` and the following `end`,
    /// and consume them
    pub fn between(&mut self, start: u8, end: u8) -> Result<&'s str, ParseLogError> {
        let b = self.find_near(self.pos, start)? + 1;
        let e = self.find_far(b, end)?;
        self.pos = e + 1;
        Ok(&self.s[b..e])
    }
}

#[cfg(test)]
mod ranger_tests {
    use super::*;

    #[test]
    fn test_ranger() {
        let mut ranger = Ranger::new(r#"a [b c] "d é" 200 5 "-" "f""#);
        assert_eq!(ranger.until(b' ').unwrap(), "a");
        assert_eq!(ranger.between(b'[', b']').unwrap(), "b c");
        assert_eq!(ranger.between(b'"', b'"').unwrap(), "d é");
        assert_eq!(ranger.between(b' ', b' ').unwrap(), "200");
        assert_eq!(ranger.until(b' ').unwrap(), "5");
        assert_eq!(ranger.between(b'"', b'"').unwrap(), "-");
        assert_eq!(ranger.between(b'"', b'"').unwrap(), "f");
        assert!(ranger.between(b'"', b'"').is_err());
    }
}
