use std::path::PathBuf;

use clap::Command;
use clap::{CommandFactory, Parser, error::ErrorKind};
use jmespath::Expression;
use time::Date;
use time::macros::format_description;

use crate::report_error;

use std::num::{NonZeroU8, NonZeroUsize};

#[derive(Parser, Debug, Clone)]
#[command(name = "Log analyzer")]
#[command(version = "1.0")]
#[command(about = "Analyze JSONL logs with ease", long_about = None)]
pub struct Args {
    /// Directories to scan for log files
    #[arg(short, long, num_args=1..)]
    pub dirs: Vec<PathBuf>,

    /// Date FROM in format YYYY-MM-DD
    #[arg(short, long)]
    pub from: Option<String>,

    /// Date TO in format YYYY-MM-DD
    #[arg(short, long)]
    pub to: Option<String>,

    /// JMESPath expression filter for all lines
    #[arg(long)]
    pub filter: Option<String>,

    /// JMESPath expression to sort the final results by
    #[arg(long)]
    pub sort_by: Option<String>,

    /// Num of parallel jobs at a time
    /// (should be greater than 0 and less than thread::available_parallelism)
    /// Default - thread::available_parallelism
    #[arg(short, long)]
    pub jobs: Option<NonZeroUsize>,

    /// Should we print compact version of output
    /// without prettyfying or not
    #[arg(short, long, default_value_t = false)]
    pub compact: bool,

    /// Should we even print result or not (for benchmarking)
    #[arg(short, long, default_value_t = false)]
    pub quiete: bool,

    /// Defines approximate weight for gziped files
    /// The higher this value, the more threads system
    /// will try to use for file deflation.
    ///
    ///
    /// You should use this value with jobs >= 4, otherwise
    /// this argument will not have any impact.
    ///
    ///
    /// Restrictions: ```1 <= gz_ratio <= 50```
    #[arg(long)]
    gz_ratio: Option<NonZeroU8>,

    /// Maximum memory usage (megabytes) for app
    /// Right now it won't work for sorting
    /// because sorting still requires
    /// all items in memory
    ///
    /// Accepts values in range 1..256.
    ///
    /// # Defaults to
    /// 100Mb
    ///
    /// # Todo
    /// External sorting is planned
    #[arg(long)]
    max_mem: Option<NonZeroU8>,
}

pub struct ParsedArgs<'a> {
    pub dirs: Vec<PathBuf>,

    pub from: Option<Date>,

    pub to: Option<Date>,

    pub filter: Option<Expression<'a>>,

    pub sort_by: Option<Expression<'a>>,

    pub jobs: NonZeroUsize,

    pub compact: bool,

    pub quiete: bool,

    pub gz_ratio: Option<NonZeroU8>,

    pub max_mem_mb: NonZeroU8,
}

impl<'a> ParsedArgs<'a> {
    fn parse_jmespath(
        name: &str,
        expr: &'a str,
        cmd: &mut Command,
    ) -> Expression<'a> {
        let comp_res = jmespath::compile(expr);

        match comp_res {
            Ok(expr) => expr,
            Err(comp_err) => cmd
                .error(
                    ErrorKind::InvalidValue,
                    format!(
                        "{} is not a valid JMESPATH. {}",
                        name, comp_err
                    ),
                )
                .exit(),
        }
    }

    fn parse_date(
        name: &str,
        expr: &str,
        cmd: &mut Command,
    ) -> Date {
        match Date::parse(
            expr,
            format_description!("[year]-[month]-[day]"),
        ) {
            Ok(date) => date,
            Err(err) =>  {
                cmd.error(
                        ErrorKind::InvalidValue,
                        format!(
                            "Arg {} is invalid.String should be valid ISO_8601 standard. Error: {}",
                            name,
                            err
                        ),
                    )
                    .exit()
            }
        }
    }

    fn parse_num_of_jobs(
        jobs: Option<NonZeroUsize>
    ) -> NonZeroUsize {
        let available_parallelism =
            std::thread::available_parallelism();

        match jobs {
            Some(jobs) => match available_parallelism {
                Ok(cpus) => {
                    if jobs > cpus {
                        report_error(
                            String::from(
                                "Number of jobs exceeds number of available cpus on you machine. Using available cpus count",
                            ),
                            None,
                        );

                        return cpus;
                    }

                    jobs
                }
                Err(err) => {
                    report_error(
                        String::from(
                            "Could not check available paralellism. Using provided number of jobs",
                        ),
                        Some(err.to_string()),
                    );

                    jobs
                }
            },
            None => match available_parallelism {
                Ok(cpus) => cpus,
                Err(err) => {
                    report_error(
                        String::from(
                            "Could not determine available parallelism. Using 1 thread as default",
                        ),
                        Some(err.to_string()),
                    );

                    NonZeroUsize::MIN
                }
            },
        }
    }

    fn parse_gz_ratio(
        ratio: Option<NonZeroU8>,
        cmd: &mut Command,
    ) -> Option<NonZeroU8> {
        if let Some(ratio) = ratio {
            let ratio = ratio.get();
            if ratio > 50 {
                cmd.error(
                        ErrorKind::InvalidValue,
                        "Arg 'gz_ratio' is invalid, it can't be less than 1 and bigger than 50",
                    )
                    .exit()
            }
        }

        ratio
    }
}

impl<'a> From<&'a Args> for ParsedArgs<'a> {
    fn from(args: &'a Args) -> Self {
        let Args {
            filter,
            sort_by,
            from,
            to,
            jobs,
            dirs,
            quiete,
            compact,
            gz_ratio,
            max_mem,
        } = args;

        let mut cmd = Args::command();

        let filter = match filter {
            Some(filter) => {
                let expr = Self::parse_jmespath(
                    "filter", filter, &mut cmd,
                );
                Some(expr)
            }
            None => None,
        };

        let sort_by = match sort_by {
            Some(sort) => {
                let expr = Self::parse_jmespath(
                    "sort-by", sort, &mut cmd,
                );

                Some(expr)
            }
            None => None,
        };

        let from: Option<Date> = if let Some(from) = from {
            let date =
                Self::parse_date("from", from, &mut cmd);
            Some(date)
        } else {
            None
        };

        let to: Option<Date> = if let Some(to) = to {
            let date = Self::parse_date("to", to, &mut cmd);
            Some(date)
        } else {
            None
        };

        let jobs = Self::parse_num_of_jobs(*jobs);

        Self {
            filter,
            sort_by,
            from,
            to,
            jobs,
            dirs: dirs.clone(),
            quiete: *quiete,
            compact: *compact,
            gz_ratio: Self::parse_gz_ratio(
                *gz_ratio, &mut cmd,
            ),
            max_mem_mb: max_mem.unwrap_or(
                NonZeroU8::new(100)
                    .expect("Value should be acceptable by NonZeroU8 (0 < x <= 256)"),
            ),
        }
    }
}
