use crate::{LogLine, StrInterner, TrendComputer};
use crate::md::{Printer, Section, View};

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
    printer.print_groups(
        &section,
        log_lines,
        |_: &&LogLine| true,
        |line| interner.interned(line.user_agent, "-"),
        trend_computer,
    );
}
