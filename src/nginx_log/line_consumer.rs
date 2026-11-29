use {
    crate::{
        Date,
        FullLogLine,
    },
};

pub trait LineConsumer {
    fn start_eating(
        &mut self,
        _first_date: Date,
    ) {
    }
    fn eat_line(
        &mut self,
        log_line: &FullLogLine<'_>,
        raw_line: &str,
        filtered_out: bool,
    );
    fn end_eating(
        &mut self,
    ) {
    }
}

