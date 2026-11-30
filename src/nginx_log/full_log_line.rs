use {
    crate::*,
    std::num::ParseIntError,
    thiserror::Error,
};

#[derive(Debug, Error)]
pub enum ParseLogError {
    #[error("invalid log line {0:?}")]
    InvalidLogLine(String),
    #[error("character not found {0:?}")]
    CharNotFound(char),
    #[error("date parse error")]
    InvalidDateTime(#[from] ParseDateTimeError),
    #[error("expected int")]
    IntExpected(#[from] ParseIntError),
}

/// A line of the access log, parsed but borrowing its strings
/// from the read buffer.
#[derive(Debug, Clone, Copy)]
pub struct FullLogLine<'s> {
    pub remote_addr: &'s str,
    pub date_time: DateTime,
    pub method: Method,
    pub path: &'s str,
    pub status: u16,
    pub bytes_sent: u64,
    pub referer: Option<&'s str>,
    pub user_agent: Option<&'s str>,
}

/// Split around the first occurrence of an ASCII byte
fn split_once_byte(s: &str, b: u8) -> Option<(&str, &str)> {
    let i = s.bytes().position(|c| c == b)?;
    Some((&s[..i], &s[i + 1..]))
}

/// Interpret nginx's `"-"` as an absent value
fn present(s: &str) -> Option<&str> {
    if s == "-" { None } else { Some(s) }
}

impl<'s> FullLogLine<'s> {
    pub fn parse(s: &'s str) -> Result<Self, ParseLogError> {
        let mut ranger = Ranger::new(s);
        let remote_addr = ranger.until(b' ')?;
        let date_time = DateTime::from_nginx(ranger.between(b'[', b']')?)?;
        let request = ranger.between(b'"', b'"')?;
        let (method, rest) = match split_once_byte(request, b' ') {
            Some((method, rest)) => (Method::from(method), rest),
            None => (Method::None, request),
        };
        // the path ends before the query or the protocol
        let path_end = memchr::memchr2(b' ', b'?', rest.as_bytes()).unwrap_or(rest.len());
        let path = &rest[..path_end];
        let status = ranger.between(b' ', b' ')?.parse()?;
        let bytes_sent = ranger.until(b' ')?.parse()?;
        let referer = present(ranger.between(b'"', b'"')?);
        let user_agent = ranger
            .between(b'"', b'"')
            .ok()
            .and_then(present);
        Ok(Self {
            remote_addr,
            date_time,
            method,
            path,
            status,
            bytes_sent,
            referer,
            user_agent,
        })
    }
    pub fn date(&self) -> Date {
        self.date_time.date
    }
    pub fn time(&self) -> Time {
        self.date_time.time
    }
    pub fn to_log_line(&self, plan: LoadPlan, interners: &mut LineInterners) -> LogLine {
        fn keep(
            s: Option<&str>,
            kept: bool,
            interner: &mut StrInterner,
        ) -> Option<Sym> {
            s.filter(|_| kept).map(|s| interner.intern(s))
        }
        LogLine {
            remote_addr: keep(Some(self.remote_addr), plan.remote_addr, &mut interners.remote_addr),
            date_time: self.date_time,
            date_idx: 0,
            method: self.method,
            path: keep(Some(self.path), plan.path, &mut interners.path),
            status: self.status,
            bytes_sent: self.bytes_sent,
            referer: keep(self.referer, plan.referer, &mut interners.referer),
            user_agent: keep(self.user_agent, plan.user_agent, &mut interners.user_agent),
        }
    }
}

#[cfg(test)]
mod log_line_parsing_tests {

    use super::*;

    static SIO_PULL_LINE: &str = r#"10.232.28.160 - - [22/Jan/2021:02:49:30 +0000] "GET /socket.io/?EIO=3&transport=polling&t=NSd_nu- HTTP/1.1" 200 99 "https://miaou.dystroy.org/3" "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/73.0.3683.103 Safari/537.36""#;
    #[test]
    fn parse_sio_line() {
        let ll = FullLogLine::parse(SIO_PULL_LINE).unwrap();
        assert_eq!(ll.remote_addr, "10.232.28.160");
        assert_eq!(ll.method, Method::Get);
        assert_eq!(ll.path, "/socket.io/");
        assert_eq!(ll.status, 200);
        assert_eq!(ll.bytes_sent, 99);
        assert_eq!(ll.referer, Some("https://miaou.dystroy.org/3"));
        assert_eq!(
            ll.user_agent,
            Some("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/73.0.3683.103 Safari/537.36"),
        );
    }

    static NO_PROTOCOL_LINE: &str = r#"10.232.28.160 - - [22/Jan/2021:02:49:30 +0000] "GET /a/b?c=d" 200 99 "-" "-""#;
    #[test]
    fn parse_no_protocol_line() {
        let ll = FullLogLine::parse(NO_PROTOCOL_LINE).unwrap();
        assert_eq!(ll.method, Method::Get);
        assert_eq!(ll.path, "/a/b");
    }

    static NO_USER_AGENT_LINE: &str = "10.232.28.160 - - [22/Jan/2021:02:49:30 +0000] \"GET /index.html HTTP/1.1\" 200 99 \"-\"\n";
    #[test]
    fn parse_no_user_agent_line() {
        let ll = FullLogLine::parse(NO_USER_AGENT_LINE).unwrap();
        assert_eq!(ll.path, "/index.html");
        assert_eq!(ll.referer, None);
        assert_eq!(ll.user_agent, None);
    }

    #[test]
    fn load_plan() {
        let raw = FullLogLine::parse(SIO_PULL_LINE).unwrap();
        let plan = LoadPlan {
            path: true,
            user_agent: true,
            ..Default::default()
        };
        let mut interners = LineInterners::default();
        let ll = raw.to_log_line(plan, &mut interners);
        assert_eq!(ll.remote_addr, None);
        assert_eq!(interners.path.resolve(ll.path.unwrap()), "/socket.io/");
        assert_eq!(ll.referer, None);
        assert_eq!(interners.user_agent.resolve(ll.user_agent.unwrap()), raw.user_agent.unwrap());
        assert_eq!(ll.status, 200);
    }

    static NO_VERB_LINE: &str = r#"119.142.145.250 - - [10/Jan/2021:10:27:01 +0000] "\x16\x03\x01\x00u\x01\x00\x00q\x03\x039a\xDF\xCA\x90\xB1\xB4\xC2SB\x96\xF0\xB7\x96CJD\xE1\xBF\x0E\xE1Y\xA2\x87v\x1D\xED\xBDo\x05A\x9D\x00\x00\x1A\xC0/\xC0+\xC0\x11\xC0\x07\xC0\x13\xC0\x09\xC0\x14\xC0" 400 173 "-" "-""#;
    #[test]
    fn parse_no_method_line() {
        let ll = FullLogLine::parse(NO_VERB_LINE).unwrap();
        assert_eq!(ll.method, Method::None);
        assert_eq!(ll.status, 400);
        assert_eq!(ll.bytes_sent, 173);
        assert_eq!(ll.referer, None);
        assert_eq!(ll.user_agent, None);
    }


    static ISSUE_3_LINE: &str = r#"0.0.0.0 - - [2021-03-03T09:08:37+08:00] "GET /zhly/assets/guide/audit-opinion.png HTTP/1.1" 200 3911 "http://0.0.0.0:8091/zhly/" "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/90.0.4427.5 Safari/537.36" "-""#;
    #[test]
    fn parse_issue_3_line() {
        let ll = FullLogLine::parse(ISSUE_3_LINE).unwrap();
        assert_eq!(ll.remote_addr, "0.0.0.0");
        assert_eq!(ll.method, Method::Get);
        assert_eq!(ll.status, 200);
        assert!(ll.user_agent.unwrap().ends_with("Safari/537.36"));
    }
}
