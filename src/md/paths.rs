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
    printer.print_groups(
        &section,
        log_lines,
        |line| all_paths || !line.path.map_or(false, |p| resources[p]),
        |line| interner.interned(line.path, ""),
        trend_computer,
    );
}
