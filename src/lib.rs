use clap::Parser;
use rayon::prelude::*;

mod args;
mod errors;
mod file_processing;
pub mod iter;
mod styler;
mod utils;

pub use errors::AppError;

use crate::args::ParsedArgs;
use crate::file_processing::{
    FileLineData, get_all_log_lines_iter,
    get_all_log_lines_parallel_iter,
};
use crate::styler::print_prittified_logs;

pub use utils::report_error;

pub fn run() -> Result<(), errors::AppError> {
    let raw_args = args::Args::parse();
    let args = args::ParsedArgs::from(&raw_args);

    let mut all_lines: Vec<FileLineData> =
        if args.jobs.get() == 1 {
            sequential_path(&args).collect()
        } else {
            parallel_path(&args)?.collect()
        };

    if args.sort_by.is_some() {
        all_lines.sort_by(|a, b| a.1.cmp(&b.1));
    }

    let result: Vec<String> =
        all_lines.into_iter().map(|item| item.0).collect();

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
    get_all_log_lines_iter(args)
}

fn parallel_path(
    args: &ParsedArgs
) -> Result<
    impl ParallelIterator<Item = FileLineData>,
    AppError,
> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(args.jobs.get())
        .build_global()?;

    Ok(get_all_log_lines_parallel_iter(args))
}
