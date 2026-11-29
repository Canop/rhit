use {
    rustc_hash::FxHashMap,
    std::{
        fmt,
        hash::{Hash, Hasher},
        num::NonZeroU32,
        ops::Index,
    },
};

/// The identifier of a string interned by a `StrInterner`.
///
/// It doesn't know its interner: see `StrInterner::resolve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sym(NonZeroU32);

/// Deduplicates strings. Interned strings are never freed.
#[derive(Debug, Default)]
pub struct StrInterner {
    syms: FxHashMap<&'static str, Sym>,
    values: Vec<&'static str>,
}

/// Values computed once per string of a `StrInterner`, indexed by `Sym`.
///
/// Like `StrInterner::resolve`, only valid for the interner's symbols.
#[derive(Debug)]
pub struct SymTable<T>(Vec<T>);

/// A string with its symbol, hashed and compared by symbol
#[derive(Debug, Clone, Copy)]
pub struct InternedStr {
    sym: Option<Sym>,
    s: &'static str,
}

impl StrInterner {
    pub fn intern(&mut self, s: &str) -> Sym {
        if let Some(&sym) = self.syms.get(s) {
            return sym;
        }
        let s: &'static str = Box::leak(s.into());
        self.values.push(s);
        let sym = Sym(NonZeroU32::new(self.values.len() as u32).unwrap());
        self.syms.insert(s, sym);
        sym
    }
    /// Return the string of a `Sym` produced by this interner.
    ///
    /// With a `Sym` from another interner, this returns a wrong string
    /// or panics.
    pub fn resolve(&self, sym: Sym) -> &'static str {
        self.values[sym.0.get() as usize - 1]
    }
    /// `absent` is the string used when there's no symbol
    pub fn interned(&self, sym: Option<Sym>, absent: &'static str) -> InternedStr {
        InternedStr {
            sym,
            s: sym.map_or(absent, |sym| self.resolve(sym)),
        }
    }
    pub fn table<T>(&self, f: impl Fn(&str) -> T) -> SymTable<T> {
        SymTable(self.values.iter().map(|s| f(s)).collect())
    }
    pub fn len(&self) -> usize {
        self.values.len()
    }
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

impl<T> Index<Sym> for SymTable<T> {
    type Output = T;
    fn index(&self, sym: Sym) -> &T {
        &self.0[sym.0.get() as usize - 1]
    }
}

impl PartialEq for InternedStr {
    fn eq(&self, other: &Self) -> bool {
        self.sym == other.sym
    }
}
impl Eq for InternedStr {}
impl Hash for InternedStr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.sym.hash(state);
    }
}
impl fmt::Display for InternedStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.s.fmt(f)
    }
}

/// The interners of the string fields of a `LogBase`'s lines, one per
/// field: a `LogLine::path` must be resolved with `path`, and so on.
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
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(interner.resolve(a), "/index.html");
        assert_eq!(interner.resolve(c), "/blog");
        assert_eq!(interner.len(), 2);
        assert_eq!(interner.interned(Some(c), "-").to_string(), "/blog");
        assert_eq!(interner.interned(None, "-").to_string(), "-");
        let lengths = interner.table(str::len);
        assert_eq!(lengths[a], 11);
        assert_eq!(lengths[c], 5);
    }
}
