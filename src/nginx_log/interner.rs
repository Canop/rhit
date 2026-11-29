use {
    rustc_hash::FxHashSet,
};

/// Deduplicates strings. Interned strings are never freed.
#[derive(Debug, Default)]
pub struct StrInterner {
    set: FxHashSet<&'static str>,
}

impl StrInterner {
    pub fn intern(&mut self, s: &str) -> &'static str {
        if let Some(&interned) = self.set.get(s) {
            return interned;
        }
        let interned: &'static str = Box::leak(s.into());
        self.set.insert(interned);
        interned
    }
    pub fn len(&self) -> usize {
        self.set.len()
    }
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }
}

/// The interners of the string fields of stored log lines
#[derive(Debug, Default)]
pub struct LineInterners {
    pub remote_addr: StrInterner,
    pub path: StrInterner,
    pub referer: StrInterner,
    pub user_agent: StrInterner,
}

#[cfg(test)]
mod interner_tests {
    use super::*;

    #[test]
    fn test_interning() {
        let mut interner = StrInterner::default();
        let a = interner.intern("/index.html");
        let b = interner.intern(&String::from("/index.html"));
        let c = interner.intern("/blog");
        assert!(std::ptr::eq(a, b));
        assert_eq!(c, "/blog");
        assert_eq!(interner.len(), 2);
    }
}
