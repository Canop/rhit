use {
    crate::*,
};

/// The string fields to keep when storing log lines
#[derive(Debug, Clone, Copy, Default)]
pub struct LoadPlan {
    pub remote_addr: bool,
    pub path: bool,
    pub referer: bool,
    pub user_agent: bool,
}

impl LoadPlan {
    pub fn for_fields(fields: &Fields) -> Self {
        Self {
            remote_addr: fields.contains(Field::Ip),
            path: fields.contains(Field::Paths),
            referer: fields.contains(Field::Referers),
            user_agent: fields.contains(Field::UserAgents),
        }
    }
}
