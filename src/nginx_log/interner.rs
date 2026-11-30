use {
    rustc_hash::FxHashMap,
    std::{
        num::NonZeroU32,
        ops::Index,
    },
};

/// The identifier of a string interned by a `StrInterner`.
///
/// It doesn't know its interner: see `StrInterner::resolve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Group items by symbol of this interner, without hashing.
    ///
    /// Groups come in symbol order, the one of items without symbol last.
    pub fn group<T>(
        &self,
        items: impl Iterator<Item = T>,
        key: impl Fn(&T) -> Option<Sym>,
    ) -> Vec<(Option<Sym>, Vec<T>)> {
        let absent = self.values.len();
        let mut slots: Vec<Vec<T>> = (0..=absent).map(|_| Vec::new()).collect();
        for item in items {
            let idx = key(&item).map_or(absent, |sym| sym.0.get() as usize - 1);
            slots[idx].push(item);
        }
        slots
            .into_iter()
            .enumerate()
            .filter(|(_, items)| !items.is_empty())
            .map(|(idx, items)| {
                let sym = (idx < absent).then(|| Sym(NonZeroU32::new(idx as u32 + 1).unwrap()));
                (sym, items)
            })
            .collect()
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
        let lengths = interner.table(str::len);
        assert_eq!(lengths[a], 11);
        assert_eq!(lengths[c], 5);
    }

    #[test]
    fn test_group() {
        let mut interner = StrInterner::default();
        let a = interner.intern("a");
        let b = interner.intern("b");
        let _unused = interner.intern("c");
        let items = [(1, Some(b)), (2, None), (3, Some(a)), (4, Some(b))];
        let groups = interner.group(items.into_iter(), |&(_, sym)| sym);
        let groups: Vec<(Option<Sym>, Vec<i32>)> = groups
            .into_iter()
            .map(|(sym, items)| (sym, items.into_iter().map(|(n, _)| n).collect()))
            .collect();
        assert_eq!(groups, vec![
            (Some(a), vec![3]),
            (Some(b), vec![1, 4]),
            (None, vec![2]),
        ]);
    }
}
