use clap::Parser;

mod args;
mod errors;
mod file_processing;
pub mod iter;
mod styler;
mod utils;

pub use errors::AppError;

use crate::args::ParsedArgs;
use crate::file_processing::FileLineData;
use crate::styler::print_prittified_logs;

pub use utils::report_error;

pub fn run() -> Result<(), errors::AppError> {
    let raw_args = args::Args::parse();
    let args = args::ParsedArgs::from(&raw_args);

    let mut all_lines: Vec<FileLineData> =
        if args.jobs.get() == 1 {
            sequential_path(&args).collect()
        } else {
            parallel_path(&args)
        };

    if args.sort_by.is_some() {
        all_lines.sort();
    }

    let result: Vec<String> = all_lines
        .into_iter()
        .map(|item| item.value)
        .collect();

    if !args.quiete {
        if args.compact {
            for line in result {
                println!("{}", line);
            }
        } else {
            print_prittified_logs(result);
        }
    }

    Ok(())
}

fn sequential_path(
    args: &ParsedArgs
) -> impl Iterator<Item = FileLineData> {
    file_processing::sequential::get_all_log_lines(args)
}

fn parallel_path(args: &ParsedArgs) -> Vec<FileLineData> {
    file_processing::parallel::get_all_log_lines(args)
}
