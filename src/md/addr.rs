use {
    super::*,
    crate::*,
};

pub fn print_remote_addresses(
    log_lines: &[LogLine],
    interner: &StrInterner,
    printer: &Printer,
    trend_computer: Option<&TrendComputer>,
) {
    let limit = match printer.detail_level {
        0 => 3,
        1 => 5,
        l => l * 10,
    };
    let section = Section {
        groups_name: "remote IP addresses",
        group_key: "IP address",
        view: View::Limited(limit),
        changes: true,
    };
    let groups = group_by_sym(log_lines.iter(), interner, |line| line.remote_addr, "");
    printer.print_groups(&section, groups, log_lines.len(), trend_computer);
}

