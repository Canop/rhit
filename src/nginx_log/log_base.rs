use {
    crate::*,
    std::{
        path::PathBuf,
    },
};

/// the content for a base being built
#[derive(Default)]
struct BaseContent {
    load_plan: LoadPlan,
    interners: LineInterners,
    lines: Vec<LogLine>,
    bar_idx: usize,
    unfiltered_histogram: DateHistogram,
    filtered_histogram: DateHistogram,
}

impl LineConsumer for BaseContent {
    fn start_eating(
        &mut self,
        first_date: Date,
    ) {
        self.unfiltered_histogram.bars.push(DateBar::new(first_date));
        self.filtered_histogram.bars.push(DateBar::new(first_date));
    }
    fn eat_line(
        &mut self,
        log_line: &FullLogLine<'_>,
        _raw_line: &str,
        filtered_out: bool,
    ) {
        let ubars = &mut self.unfiltered_histogram.bars;
        let fbars = &mut self.filtered_histogram.bars;
        // both histograms are synchronized, we create
        // bars even when there's no filtered hit
        let date = log_line.date();
        if date != ubars[self.bar_idx].date {
            // files may overlap (eg one per vhost), so the date may already have a bar
            self.bar_idx = match ubars.iter().position(|b| b.date == date) {
                Some(idx) => idx,
                None => {
                    ubars.push(DateBar::new(date));
                    fbars.push(DateBar::new(date));
                    ubars.len() - 1
                }
            };
        }
        ubars[self.bar_idx].hits += 1;
        ubars[self.bar_idx].bytes_sent += log_line.bytes_sent;
        if !filtered_out {
            fbars[self.bar_idx].hits += 1;
            fbars[self.bar_idx].bytes_sent += log_line.bytes_sent;
            let mut log_line = log_line.to_log_line(self.load_plan, &mut self.interners);
            log_line.date_idx = self.bar_idx as u32;
            self.lines.push(log_line);
        }
    }
    /// Sort the bars by date, if needed, and update the
    /// date indexes of the lines
    fn end_eating(
        &mut self,
    ) {
        let bars = &self.unfiltered_histogram.bars;
        if bars.is_sorted_by_key(|b| b.date) {
            return;
        }
        let mut order: Vec<usize> = (0..bars.len()).collect();
        order.sort_by_key(|&i| bars[i].date);
        let mut new_idx = vec![0; order.len()];
        for (new, &old) in order.iter().enumerate() {
            new_idx[old] = new as u32;
        }
        for histogram in [&mut self.unfiltered_histogram, &mut self.filtered_histogram] {
            histogram.bars = order.iter().map(|&i| histogram.bars[i].clone()).collect();
        }
        for line in &mut self.lines {
            line.date_idx = new_idx[line.date_idx as usize];
        }
    }
}

pub struct LogBase {
    pub dates: Vec<Date>, // all the days covering the observed period
    pub filterer: Filterer,
    pub lines: Vec<LogLine>,
    pub interners: LineInterners,
    pub filtered_histogram: DateHistogram,
    pub filtered_count: u64,
    pub unfiltered_histogram: DateHistogram,
    pub unfiltered_count: u64,
}

impl LogBase {
    pub fn new(
        paths: &[PathBuf],
        args: &args::Args,
    ) -> Result<Self, RhitError> {
        let mut base_content = BaseContent {
            load_plan: LoadPlan::for_fields(&args.fields),
            ..Default::default()
        };
        let mut file_reader = FileReader::new(paths, args, &mut base_content)?;
        time!("reading files", file_reader.read_all_files())?;
        let filterer = file_reader.filterer();
        let BaseContent {
            lines,
            interners,
            unfiltered_histogram,
            filtered_histogram,
            ..
        } = base_content;
        let mut unfiltered_count = 0;
        let mut dates = Vec::new();
        for bar in &unfiltered_histogram.bars {
            unfiltered_count += bar.hits;
            dates.push(bar.date);
        }
        if unfiltered_count == 0 {
            return Err(RhitError::NoHitInPaths(paths.to_vec()));
        }
        let filtered_count = filtered_histogram.total_hits();
        Ok(Self {
            dates,
            filterer,
            lines,
            interners,
            filtered_histogram,
            filtered_count,
            unfiltered_histogram,
            unfiltered_count,
        })
    }
    pub fn start_time(&self) -> Date {
        self.dates[0]
    }
    pub fn end_time(&self) -> Date {
        self.dates[self.dates.len() - 1]
    }
    pub fn day_count(&self) -> usize {
        self.dates.len()
    }
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[cfg(test)]
mod base_content_tests {
    use super::*;

    fn line(day: u8, bytes: u64) -> String {
        format!(r#"1.2.3.4 - - [{day:02}/Jan/2021:10:00:00 +0000] "GET / HTTP/1.1" 200 {bytes} "-" "-""#)
    }

    #[test]
    fn overlapping_files() {
        let mut content = BaseContent::default();
        content.start_eating(Date::new(2021, 1, 1).unwrap());
        // a first file with days 1 and 3, then a second one with days 1 and 2
        for (day, bytes) in [(1, 1), (3, 2), (1, 4), (2, 8)] {
            let raw = line(day, bytes);
            let ll = FullLogLine::parse(&raw).unwrap();
            content.eat_line(&ll, &raw, false);
        }
        content.end_eating();
        let bars = &content.unfiltered_histogram.bars;
        let days: Vec<u8> = bars.iter().map(|b| b.date.day).collect();
        assert_eq!(days, vec![1, 2, 3]);
        let bytes: Vec<u64> = bars.iter().map(|b| b.bytes_sent).collect();
        assert_eq!(bytes, vec![5, 8, 2]);
        let filtered_days: Vec<u8> = content.filtered_histogram.bars.iter().map(|b| b.date.day).collect();
        assert_eq!(filtered_days, days);
        for line in &content.lines {
            assert_eq!(bars[line.date_idx as usize].date, line.date());
        }
    }
}

