use std::{
    fmt::Display,
    fs,
    io::{Write, stderr},
    path::PathBuf,
};

use time::{Date, OffsetDateTime};

use crate::AppError;

pub fn get_file_created_date(
    file: &PathBuf
) -> Option<Date> {
    let file_metadata_res = fs::metadata(file);

    match file_metadata_res {
        Ok(metadata) => {
            let created_res = metadata.created();

            match created_res {
                Ok(created_system_time) => Some(
                    OffsetDateTime::from(
                        created_system_time,
                    )
                    .date(),
                ),
                Err(_) => None,
            }
        }
        Err(_) => None,
    }
}

pub fn check_dir_existence(
    dir: &PathBuf
) -> Result<(), AppError> {
    let check = fs::exists(dir);

    match check {
            Ok(res) => {
                if !res {
                    return Err(AppError::DirectoryNotFound(dir.to_string_lossy().to_string()))
                }

                Ok(())
            }
            Err(err) => Err(AppError::DirectoryExistenceCouldNotBeCheckedDueToError(dir.to_string_lossy().to_string(), err.to_string()))
        }
}

pub fn report_error(
    err: impl Display,
    reason: Option<String>,
) {
    if let Some(reason) = reason {
        let _ = writeln!(
            stderr(),
            "{}. Reason: {}",
            err,
            reason
        );
    } else {
        let _ = writeln!(stderr(), "{}", err);
    }
}
