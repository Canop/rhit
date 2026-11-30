use {
    super::*,
    crate::*,
};

pub fn print_methods(
    log_lines: &[LogLine],
    printer: &Printer,
    trend_computer: Option<&TrendComputer>,
) {
    let section = Section {
        groups_name: "methods",
        group_key: "method",
        view: View::Full,
        changes: false,
    };
    let groups = group_by_key(log_lines.iter(), |line| line.method);
    printer.print_groups(&section, groups, log_lines.len(), trend_computer);
}

