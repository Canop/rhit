use {
    crate::*,
    rustc_hash::FxHashMap,
    std::hash::Hash,
};

/// Group lines by a hashed key
pub fn group_by_key<'b, T: Hash + Eq>(
    lines: impl Iterator<Item = &'b LogLine>,
    key: impl Fn(&LogLine) -> T,
) -> Vec<(T, Vec<&'b LogLine>)> {
    let mut groups: FxHashMap<T, Vec<&'b LogLine>> = FxHashMap::default();
    for line in lines {
        groups.entry(key(line)).or_default().push(line);
    }
    groups.into_iter().collect()
}

/// Group lines by the symbol of one of their string fields.
///
/// `interner` must be the interner of that field, and `absent` is the
/// value displayed for lines without this field.
pub fn group_by_sym<'b>(
    lines: impl Iterator<Item = &'b LogLine>,
    interner: &StrInterner,
    key: impl Fn(&LogLine) -> Option<Sym>,
    absent: &'static str,
) -> Vec<(&'static str, Vec<&'b LogLine>)> {
    interner
        .group(lines, |line| key(line))
        .into_iter()
        .map(|(sym, lines)| (sym.map_or(absent, |sym| interner.resolve(sym)), lines))
        .collect()
}
