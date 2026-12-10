use crate::{
    args::ParsedArgs,
    file_processing::common::{
        get_file_lines_iter, handle_line, log_readers_iter,
    },
};

use super::types::*;

pub fn get_all_log_lines(
    args: &ParsedArgs
) -> impl Iterator<Item = FileLineData> {
    let ParsedArgs {
        dirs,
        filter,
        sort_by,
        ..
    } = args;

    log_readers_iter(dirs.iter(), args)
        .map(get_file_lines_iter)
        .flatten()
        .filter_map(|line| {
            handle_line(line, filter, sort_by)
        })
}
