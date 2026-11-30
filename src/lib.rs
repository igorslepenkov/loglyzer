use rayon::prelude::*;

mod args;
mod errors;
mod file_processing;
mod iter;
mod styler;
mod utils;

pub use errors::AppError;

use crate::args::Args;
use crate::file_processing::{
    FileLineData, get_all_log_lines_iter,
};
use crate::styler::print_prittified_logs;

pub use utils::report_error;

pub fn run() -> Result<(), errors::AppError> {
    let args = Args::init().unwrap();

    let args = args.parse_args()?;

    rayon::ThreadPoolBuilder::new()
        .num_threads(args.jobs.get())
        .build_global()?;

    let mut all_lines: Vec<FileLineData> =
        get_all_log_lines_iter(&args).collect();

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
