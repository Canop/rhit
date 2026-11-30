use {
    crate::*,
};

/// A line in the access log, describing a hit, as stored for analysis.
///
/// String fields are symbols to resolve with the interner of the same
/// name in the base's `LineInterners`, `None` when not in the load plan.
/// `referer` and `user_agent` are also `None` when absent from the log.
// perf note: parsing the remote adress as IP is costly
// (app is about 3% faster if I replace this field with a string)
#[derive(Debug)]
pub struct LogLine {
    pub remote_addr: Option<Sym>,
    pub date_time: DateTime,
    pub date_idx: u32,
    pub method: Method,
    pub path: Option<Sym>,
    pub status: u16,
    pub bytes_sent: u64,
    pub referer: Option<Sym>,
    pub user_agent: Option<Sym>,
}

impl DateIndexed for LogLine {
    fn date_idx(&self) -> usize {
        self.date_idx as usize
    }
    fn bytes(&self) -> u64 {
        self.bytes_sent
    }
}
impl DateIndexed for &LogLine {
    fn date_idx(&self) -> usize {
        self.date_idx as usize
    }
    fn bytes(&self) -> u64 {
        self.bytes_sent
    }
}

pub fn is_resource_path(s: &str) -> bool {
    s.ends_with(".png")
        || s.ends_with(".css")
        || s.ends_with(".svg")
        || s.ends_with(".jpg")
        || s.ends_with(".jpeg")
        || s.ends_with(".gif")
        || s.ends_with(".ico")
        || s.ends_with(".js")
        || s.ends_with(".woff2")
        || s.ends_with(".webp")
    // verified to be much much slower:
    // lazy_regex::bytes_regex_is_match!(
    //     "\\.(png|css|svg|jpe?g|gif|ico|js|woff2|webp)$",
    //     s.as_bytes(),
    // )
}

impl LogLine {
    pub fn date(&self) -> Date {
        self.date_time.date
    }
    pub fn time(&self) -> Time {
        self.date_time.time
    }
}
