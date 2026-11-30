use {
    std::str::FromStr,
    thiserror::Error,
};

/// one of the tables that can be displayed
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    Dates,
    Times,
    Methods,
    Status,
    Ip,
    Referers,
    Paths,
    UserAgents,
}

pub static DEFAULT_FIELDS: &[Field] = &[
    Field::Dates,
    Field::Status,
    Field::Referers,
    Field::Paths,
];

pub static ALL_FIELDS: &[Field] = &[
    Field::Dates,
    Field::Times,
    Field::Methods,
    Field::Status,
    Field::Ip,
    Field::Referers,
    Field::Paths,
    Field::UserAgents,
];

#[derive(Debug, Clone, PartialEq)]
pub struct Fields(pub Vec<Field>);

impl Default for Fields {
    fn default() -> Self {
        Self (DEFAULT_FIELDS.to_vec())
    }
}

impl Fields {
    fn empty() -> Self {
        Self(Vec::new())
    }
    fn all() -> Self {
        Self(ALL_FIELDS.to_vec())
    }
    pub fn contains(&self, tbl: Field) -> bool {
        self.0.contains(&tbl)
    }
    pub fn remove(&mut self, removed: Field) {
        self.0.retain(|&f| f!=removed);
    }
    // add a field, preventing duplicates
    // (may be used when the field is present to reorder)
    pub fn add(&mut self, added: Field) {
        self.remove(added);
        self.0.push(added);
    }
}

impl IntoIterator for Fields {
    type Item = Field;
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Field {
    /// The accepted names, the main one first, then the short one
    /// and optional aliases. All names are lowercase.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Self::Dates => &["date", "d", "dates"],
            Self::Times => &["time", "t", "times"],
            Self::Methods => &["method", "m", "methods"],
            Self::Status => &["status", "s"],
            Self::Ip => &["ip", "i", "ips"],
            Self::Referers => &["referer", "r", "ref", "referers", "referrer", "referrers"],
            Self::Paths => &["path", "p", "paths"],
            Self::UserAgents => &["ua", "u", "useragent", "useragents"],
        }
    }
}

static ALL_NAMES: &[&str] = &["all", "a"];

/// Return a description of the valid field names, eg "date (d), time (t), ..."
pub fn field_names_help() -> String {
    ALL_FIELDS
        .iter()
        .map(|field| field.names())
        .chain(std::iter::once(ALL_NAMES))
        .map(|names| format!("{} ({})", names[0], names[1]))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Error)]
pub enum ParseFieldError {
    #[error(
        "unrecognized field {0:?}. Valid fields: {names}. \
        Add fields with '+' or ',' and remove them with '-'.",
        names = field_names_help(),
    )]
    UnrecognizedField(String),
}

impl Fields {
    fn apply(&mut self, word: &str, negative: bool) -> Result<(), ParseFieldError> {
        let word = word.to_ascii_lowercase();
        if ALL_NAMES.contains(&word.as_str()) {
            *self = if negative { Self::empty() } else { Self::all() };
            return Ok(());
        }
        let field = ALL_FIELDS
            .iter()
            .copied()
            .find(|field| field.names().contains(&word.as_str()))
            .ok_or(ParseFieldError::UnrecognizedField(word))?;
        if negative {
            self.remove(field);
        } else {
            self.add(field);
        }
        Ok(())
    }
}

impl FromStr for Fields {
    type Err = ParseFieldError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut fields = if value.starts_with('+') || value.starts_with('-') {
            // if it starts with an addition or removal, the default set is implied
            Fields::default()
        } else {
            Fields::empty()
        };
        let mut negative = false;
        let mut word_start = None;
        let end = std::iter::once((value.len(), ','));
        for (idx, c) in value.char_indices().chain(end) {
            match c {
                '+' | '-' | ',' | ' ' => {
                    if let Some(start) = word_start.take() {
                        fields.apply(&value[start..idx], negative)?;
                    }
                    negative = c == '-';
                }
                _ => {
                    word_start.get_or_insert(idx);
                }
            }
        }
        Ok(fields)
    }
}

#[cfg(test)]
mod fields_parsing_tests {
    use {
        super::*,
        super::Field::*,
    };

    #[test]
    fn parse_fields_explicit() {
        assert_eq!(
            Fields::from_str("paths").unwrap(),
            Fields(vec![Paths]),
        );
        assert_eq!(
            Fields::from_str("p").unwrap(),
            Fields(vec![Paths]),
        );
        assert_eq!(
            Fields::from_str("ip,date,ref").unwrap(),
            Fields(vec![Ip, Dates, Referers]),
        );
        assert_eq!(
            Fields::from_str("ip+date+ref").unwrap(),
            Fields(vec![Ip, Dates, Referers]),
        );
        assert_eq!(
            Fields::from_str("i,d,ref").unwrap(),
            Fields(vec![Ip, Dates, Referers]),
        );
        assert_eq!(
            Fields::from_str("i+d+r").unwrap(),
            Fields(vec![Ip, Dates, Referers]),
        );
        assert_eq!(
            Fields::from_str("method,status,ip,date,ref").unwrap(),
            Fields(vec![Methods, Status, Ip, Dates, Referers]),
        );
    }

    #[test]
    fn parse_fields_no_duplicate() {
        assert_eq!(
            Fields::from_str("paths,p").unwrap(),
            Fields(vec![Paths]),
        );
        assert_eq!(
            Fields::from_str("referer,method,status,ip,date,ref").unwrap(),
            Fields(vec![Methods, Status, Ip, Dates, Referers]),
        );
    }

    #[test]
    fn parse_fields_all() {
        assert_eq!(
            Fields::from_str("a").unwrap(),
            Fields(ALL_FIELDS.to_vec()),
        );
        assert_eq!(
            Fields::from_str("all").unwrap(),
            Fields(ALL_FIELDS.to_vec()),
        );
    }

    #[test]
    fn parse_fields_add_remove_to_default() {
        assert_eq!(
            Fields::from_str("+r+i").unwrap(),
            Fields(vec![Dates, Status, Paths, Referers, Ip]),
        );
        assert_eq!(
            Fields::from_str("+s,m").unwrap(),
            Fields(vec![Dates, Referers, Paths, Status, Methods]),
        );
        assert_eq!(
            Fields::from_str("+ip-path").unwrap(),
            Fields(vec![Dates, Status, Referers, Ip]),
        );
        assert_eq!(
            Fields::from_str("-p+i,").unwrap(),
            Fields(vec![Dates, Status, Referers, Ip]),
        );
        assert_eq!(
            Fields::from_str("+i,").unwrap(),
            Fields(vec![Dates, Status, Referers, Paths, Ip]),
        );
        assert_eq!(
            Fields::from_str("-date-p").unwrap(),
            Fields(vec![Status, Referers]),
        );
        assert_eq!(
            Fields::from_str("-d-p+i+p+m").unwrap(),
            Fields(vec![Status, Referers, Ip, Paths, Methods]),
        );
    }

    #[test]
    fn parse_fields_algebric_no_default() {
        assert_eq!(
            Fields::from_str("all+ref+i").unwrap(),
            Fields(vec![Dates, Times, Methods, Status, Paths, UserAgents, Referers, Ip]),
        );
        assert_eq!(
            Fields::from_str("all-ref-i").unwrap(),
            Fields(vec![Dates, Times, Methods, Status, Paths, UserAgents]),
        );
        assert_eq!(
            Fields::from_str("s-m").unwrap(),
            Fields(vec![Status]),
        );
        assert_eq!(
            Fields::from_str("all-i,").unwrap(),
            Fields(vec![Dates, Times, Methods, Status, Referers, Paths, UserAgents]),
        );
        assert_eq!(
            Fields::from_str("all-date-p").unwrap(),
            Fields(vec![Times, Methods, Status, Ip, Referers, UserAgents]),
        );
    }

    #[test]
    fn parse_fields_aliases() {
        assert_eq!(
            Fields::from_str("UA,Referrers,ips").unwrap(),
            Fields(vec![UserAgents, Referers, Ip]),
        );
        assert_eq!(
            Fields::from_str("+useragent-r").unwrap(),
            Fields(vec![Dates, Status, Paths, UserAgents]),
        );
    }

    #[test]
    fn field_names_consistency() {
        let mut seen: Vec<&str> = ALL_NAMES.to_vec();
        for field in ALL_FIELDS {
            let names = field.names();
            assert!(names.len() >= 2, "{field:?} needs a main and a short name");
            assert_eq!(names[1].len(), 1, "{field:?} short name must be one char");
            for name in names {
                assert_eq!(*name, name.to_ascii_lowercase(), "{name:?} must be lowercase");
                assert!(!seen.contains(name), "{name:?} is used twice");
                seen.push(name);
            }
        }
    }

    #[test]
    fn parse_fields_unrecognized() {
        for (value, word) in [
            ("pathx", "pathx"),
            ("zz", "zz"),
            ("user-agent", "user"),
            ("+i,agent", "agent"),
            ("abc", "abc"),
        ] {
            match Fields::from_str(value) {
                Err(ParseFieldError::UnrecognizedField(w)) => assert_eq!(w, word),
                other => panic!("unexpected result for {value:?}: {other:?}"),
            }
        }
    }

}
