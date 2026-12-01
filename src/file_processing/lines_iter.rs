use std::io::BufRead;

use jmespath::{Expression, Variable};

use crate::AppError;
use crate::utils::report_error;

use super::sort_key::SortKey;
use super::types::FileLineData;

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

pub fn handle_line_batch(
    batch: Vec<String>,
    filter: &Option<Expression>,
    sort: &Option<Expression>,
) -> Vec<FileLineData> {
    batch
        .into_iter()
        .filter_map(|line| handle_line(line, filter, sort))
        .collect()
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

                        Some((line, Some(sort_key)))
                    } else {
                        Some((line, None))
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

                    Some((line, Some(sort_key)))
                }
                Err(err) => {
                    report_error(err.to_string(), None);
                    None
                }
            }
        } else {
            Some((line, None))
        }
    }
}

fn line_passes_filter(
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

fn get_variable_from_json(
    json: &str
) -> Result<Variable, String> {
    jmespath::Variable::from_json(json)
}

fn calculate_sort_key(
    sort_expr: &Expression,
    line: &Variable,
) -> Result<SortKey, AppError> {
    let val = sort_expr.search(line);

    match val {
        Ok(val) => match SortKey::try_from(val) {
            Ok(key) => Ok(key),
            Err(err) => Err(err),
        },
        Err(err) => Err(err.into()),
    }
}
