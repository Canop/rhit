use crate::{LogLine, StrInterner, TrendComputer};
use crate::md::{group_by_sym, Printer, Section, View};

pub fn print_user_agents(
    log_lines: &[LogLine],
    interner: &StrInterner,
    printer: &Printer,
    trend_computer: Option<&TrendComputer>,
) {
    let limit = match printer.detail_level {
        0 => 10,
        l => l * 50,
    };

    let section = Section {
        groups_name: "user agents",
        group_key: "user agent",
        view: View::Limited(limit),
        changes: true,
    };
    let groups = group_by_sym(log_lines.iter(), interner, |line| line.user_agent, "-");
    printer.print_groups(&section, groups, log_lines.len(), trend_computer);
}
