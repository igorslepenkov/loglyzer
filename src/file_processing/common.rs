use std::{
    fs::{self, File, ReadDir},
    io::{BufRead, BufReader},
    path::PathBuf,
};

use jmespath::{Expression, Variable};

use crate::{
    AppError,
    args::ParsedArgs,
    iter::adapters::Walkable,
    report_error,
    utils::{check_dir_existence, get_file_created_date},
};

use super::types::*;

pub fn log_readers_iter<'a>(
    dir_iter: impl Iterator<Item = &'a PathBuf>,
    args: &ParsedArgs,
) -> impl Iterator<Item = Box<dyn BufRead + Send>> {
    dir_iter
        .filter_map(dir_filter_map)
        .walk()
        .filter_map(filter_log_files)
        .filter(|file| {
            filter_log_files_with_args(args, file)
        })
        .filter_map(buf_reader_filter_map)
}

fn dir_filter_map(dir: &PathBuf) -> Option<ReadDir> {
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
}

fn buf_reader_filter_map(
    file_path: PathBuf
) -> Option<Box<dyn BufRead + Send>> {
    let read_res =
        File::options().read(true).open(&file_path);

    match read_res {
        Ok(file) => {
            let buf_reader: Box<dyn BufRead + Send> =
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

            Some(buf_reader)
        }
        Err(err) => {
            report_error(err.to_string(), None);
            None
        }
    }
}

pub fn get_file_lines_iter(
    reader: Box<dyn BufRead + Send>
) -> impl Iterator<Item = String> {
    reader.lines().filter_map(|line_res| match line_res {
        Ok(line) => {
            if line.is_empty() {
                return None;
            }

            Some(line)
        }
        Err(err) => {
            report_error(err.to_string(), None);
            None
        }
    })
}

pub fn handle_line(
    line: String,
    filter: &Option<Expression>,
    sort: &Option<Expression>,
) -> Option<FileLineData> {
    if let Some(filter) = filter {
        match get_variable_from_json(&line) {
            Ok(var) => {
                if line_passes_filter(&var, filter) {
                    if let Some(sort_expr) = sort {
                        let sort_key =
                            match calculate_sort_key(
                                sort_expr, &var,
                            ) {
                                Ok(key) => key,
                                Err(err) => {
                                    report_error(
                                        err.to_string(),
                                        None,
                                    );
                                    return None;
                                }
                            };

                        match FileLineData::new(
                            line,
                            Some(sort_key),
                        ) {
                            Ok(data) => Some(data),
                            Err(err) => {
                                report_error(
                                    "Could not create FileLineData",
                                    Some(err.to_string()),
                                );

                                None
                            }
                        }
                    } else {
                        match FileLineData::new(line, None)
                        {
                            Ok(data) => Some(data),
                            Err(err) => {
                                report_error(
                                    "Could not create FileLineData",
                                    Some(err.to_string()),
                                );

                                None
                            }
                        }
                    }
                } else {
                    None
                }
            }
            Err(err) => {
                report_error(err.to_string(), None);
                None
            }
        }
    } else {
        if let Some(sort_expr) = sort {
            match get_variable_from_json(&line) {
                Ok(var) => {
                    let sort_key = match calculate_sort_key(
                        sort_expr, &var,
                    ) {
                        Ok(key) => key,
                        Err(err) => {
                            report_error(
                                err.to_string(),
                                None,
                            );
                            return None;
                        }
                    };

                    match FileLineData::new(
                        line,
                        Some(sort_key),
                    ) {
                        Ok(data) => Some(data),
                        Err(err) => {
                            report_error(
                                "Could not create FileLineData",
                                Some(err.to_string()),
                            );

                            None
                        }
                    }
                }
                Err(err) => {
                    report_error(err.to_string(), None);
                    None
                }
            }
        } else {
            match FileLineData::new(line, None) {
                Ok(data) => Some(data),
                Err(err) => {
                    report_error(
                        "Could not create FileLineData",
                        Some(err.to_string()),
                    );

                    None
                }
            }
        }
    }
}

pub fn get_variable_from_json(
    json: &str
) -> Result<Variable, String> {
    jmespath::Variable::from_json(json)
}

pub fn calculate_sort_key(
    sort_expr: &Expression,
    line: &Variable,
) -> Result<super::sort_key::SortKey, AppError> {
    let val = sort_expr.search(line);

    match val {
        Ok(val) => {
            match super::sort_key::SortKey::try_from(val) {
                Ok(key) => Ok(key),
                Err(err) => Err(err),
            }
        }
        Err(err) => Err(err.into()),
    }
}

pub fn line_passes_filter(
    line: &Variable,
    filter: &Expression,
) -> bool {
    match filter.search(line) {
        Ok(search_res) => {
            let bool_option = search_res.as_boolean();

            match bool_option {
                Some(value) => value,
                None => {
                    report_error(
                        format!(
                            "Filter search returned non-boolean result: {}",
                            search_res
                        ),
                        None,
                    );

                    false
                }
            }
        }
        Err(search_err) => {
            report_error(search_err.to_string(), None);
            false
        }
    }
}

pub fn filter_log_files(file: PathBuf) -> Option<PathBuf> {
    let path_str = file.to_string_lossy();

    if path_str.ends_with(".log")
        || path_str.ends_with(".log.gz")
    {
        Some(file)
    } else {
        None
    }
}

pub fn filter_log_files_with_args(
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
