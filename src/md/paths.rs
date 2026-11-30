use {
    super::*,
    crate::*,
};

pub fn print_paths(
    log_lines: &[LogLine],
    interner: &StrInterner,
    printer: &Printer,
    trend_computer: Option<&TrendComputer>,
) {
    let limit = match printer.detail_level {
        0 => 10,
        l => l * 50,
    };
    let groups_name = if printer.all_paths {
        "paths"
    } else {
        "paths (excluding resources like images, css, etc.)"
    };
    let section = Section {
        groups_name,
        group_key: "path",
        view: View::Limited(limit),
        changes: true,
    };
    let all_paths = printer.all_paths;
    let resources = interner.table(is_resource_path);
    let lines = log_lines
        .iter()
        .filter(|line| all_paths || !line.path.is_some_and(|p| resources[p]));
    let groups = group_by_sym(lines, interner, |line| line.path, "");
    printer.print_groups(&section, groups, log_lines.len(), trend_computer);
}
