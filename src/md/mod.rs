mod addr;
mod grouping;
mod paths;
mod referers;
pub mod summary;
mod status;
mod methods;
mod printer;
mod section;
mod skin;
mod user_agents;

pub use {
    grouping::*,
    printer::*,
    section::*,
};

use {
    crate::*,
};

pub fn print_analysis(
    base: &LogBase,
    printer: &Printer,
    trend_computer: Option<&TrendComputer>,
) {
    if base.is_empty() {
        return;
    }
    // note about times: the first markdown template expansion (whatever it is)
    // costs a lot when there's a filtering. I don't know exactly why.
    let lines = &base.lines;
    for field in &printer.fields.0 {
        match field {
            Field::Dates => {
                let histogram = DateHistogram::from(base);
                time!(
                    "histogram printing",
                    histogram.print(printer),
                );
            }
            Field::Times => {
                let histogram = TimeHistogram::from(base);
                time!(
                    "histogram printing",
                    histogram.print(printer),
                );
            }
            Field::Methods => {
                time!(
                    "print_methods",
                    methods::print_methods(lines, printer, trend_computer),
                );
            }
            Field::Status => {
                time!(
                    "print_status_codes",
                    status::print_status_codes(lines, printer, trend_computer),
                );
            }
            Field::Ip => {
                time!(
                    "print_remote_addresses",
                    addr::print_remote_addresses(
                        lines,
                        &base.interners.remote_addr,
                        printer,
                        trend_computer,
                    ),
                );
            }
            Field::Referers => {
                time!(
                    "print_referers",
                    referers::print_referers(
                        lines,
                        &base.interners.referer,
                        printer,
                        trend_computer,
                    ),
                );
            }
            Field::Paths => {
                time!(
                    "print_paths",
                    paths::print_paths(
                        lines,
                        &base.interners.path,
                        printer,
                        trend_computer,
                    ),
                );
            },
            Field::UserAgents => {
                time!(
                    "print_user_agents",
                    user_agents::print_user_agents(
                        lines,
                        &base.interners.user_agent,
                        printer,
                        trend_computer,
                    ),
                )
            }
        }
    }
}
