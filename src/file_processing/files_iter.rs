use std::{fs, path::PathBuf};

use crate::{
    AppError,
    args::ParsedArgs,
    file_processing::types::ThreadsSplitConfig,
    utils::{
        check_dir_existence, get_file_created_date,
        report_error,
    },
};

pub fn logs_iter_adapter<'a>(
    dir_iter: impl Iterator<Item = &'a PathBuf>,
    args: &ParsedArgs,
) -> impl Iterator<Item = PathBuf> {
    dir_iter
        .filter_map(|dir| {
            if let Err(err) = check_dir_existence(dir) {
                report_error(err.to_string(), None);

                return None;
            }

            let entries_iter_res = fs::read_dir(dir);
            match entries_iter_res {
                Ok(read_dir) => Some(read_dir),
                Err(err) => {
                    report_error(
                        AppError::CouldNotReadDirectory(
                            err.to_string(),
                        )
                        .to_string(),
                        None,
                    );

                    None
                }
            }
        })
        .flatten()
        .filter_map(|item| item.ok())
        .filter_map(|entry| {
            if entry.path().is_file() {
                Some(entry.path())
            } else {
                None
            }
        })
        .filter_map(filter_log_files)
        .filter(|file| {
            filter_log_files_with_args(args, file)
        })
}

fn filter_log_files(file: PathBuf) -> Option<PathBuf> {
    let path_str = file.to_string_lossy();

    if path_str.ends_with(".log")
        || path_str.ends_with(".log.gz")
    {
        Some(file)
    } else {
        None
    }
}

fn filter_log_files_with_args(
    args: &ParsedArgs,
    file: &PathBuf,
) -> bool {
    match (&args.from, &args.to) {
        (Some(from), Some(to)) => {
            let created = get_file_created_date(file);

            match created {
                Some(created) => {
                    created.gt(from) && created.le(to)
                }
                None => false,
            }
        }
        (Some(from), None) => {
            let created = get_file_created_date(file);

            match created {
                Some(created) => created.gt(from),
                None => false,
            }
        }
        (None, Some(to)) => {
            let created = get_file_created_date(file);

            match created {
                Some(created) => created.le(to),
                None => false,
            }
        }

        (None, None) => true,
    }
}

// fn split_jobs(
//     dirs_iter: impl Iterator<Item = ReadDir>
// ) -> (ThreadsSplitConfig, impl Iterator<Item = ReadDir>) {
//     let (plain_files, plain_bytes, gz_files, gz_bytes) =
//         dirs_iter.fold(
//             (0_usize, 0_usize, 0_usize, 0_usize),
//             |acc, dir| {},
//         );
// }
