mod files_iter;
mod lines_iter;
mod sort_key;
mod types;

use std::{
    fs::File,
    io::{BufRead, BufReader},
};

use rayon::prelude::*;

use crate::{
    args::ParsedArgs,
    file_processing::lines_iter::{
        get_file_lines_iter, handle_line_batch,
    },
    iter::adapters::Chunkable,
    report_error,
};

pub use types::FileLineData;

pub fn get_all_log_lines_parallel_iter(
    args: &ParsedArgs
) -> impl ParallelIterator<Item = FileLineData> {
    let ParsedArgs {
        dirs,
        filter,
        sort_by,
        ..
    } = args;

    files_iter::logs_iter_adapter(dirs.iter(), args)
        .filter_map(|file_path| {
            let read_res =
                File::options().read(true).open(&file_path);

            match read_res {
                Ok(file) => {
                    let buf_reader: Box<
                        dyn BufRead + Send,
                    > =
                        if file_path
                            .extension()
                            .is_some_and(|ext| ext == "gz")
                        {
                            Box::new(BufReader::new(
                        flate2::read::GzDecoder::new(file),
                    ))
                        } else {
                            Box::new(BufReader::new(file))
                        };

                    Some(get_file_lines_iter(buf_reader))
                }
                Err(err) => {
                    report_error(err.to_string(), None);
                    None
                }
            }
        })
        .flatten()
        .chunks(2000)
        .par_bridge()
        .map(|batch| {
            handle_line_batch(batch, filter, sort_by)
        })
        .flatten()
}

pub fn get_all_log_lines_iter(
    args: &ParsedArgs
) -> impl Iterator<Item = FileLineData> {
    let ParsedArgs {
        dirs,
        filter,
        sort_by,
        ..
    } = args;

    files_iter::logs_iter_adapter(dirs.iter(), args)
        .filter_map(|file_path| {
            let read_res =
                File::options().read(true).open(&file_path);

            match read_res {
                Ok(file) => {
                    let buf_reader: Box<
                        dyn BufRead + Send,
                    > =
                        if file_path
                            .extension()
                            .is_some_and(|ext| ext == "gz")
                        {
                            Box::new(BufReader::new(
                        flate2::read::GzDecoder::new(file),
                    ))
                        } else {
                            Box::new(BufReader::new(file))
                        };

                    Some(get_file_lines_iter(buf_reader))
                }
                Err(err) => {
                    report_error(err.to_string(), None);
                    None
                }
            }
        })
        .flatten()
        .filter_map(|line| {
            lines_iter::handle_line(line, filter, sort_by)
        })
}
