use std::fs::File;
use std::io::BufRead;
use std::num::NonZeroU8;
use std::path::PathBuf;
use std::thread::ScopedJoinHandle;
use std::{fs, sync::Mutex};

use crate::iter::adapters::Walkable;
use crate::{args::ParsedArgs, report_error};

use crossbeam::channel::bounded;

use super::common::*;
use super::types::*;

pub fn get_all_log_lines(
    args: &ParsedArgs
) -> Vec<FileLineData> {
    let ParsedArgs {
        dirs,
        filter,
        sort_by,
        max_mem_mb,
        jobs,
        ..
    } = args;

    let files_count = dirs
        .clone()
        .into_iter()
        .filter_map(|path| fs::read_dir(path).ok())
        .walk()
        .count();

    let read_jobs = if filter.is_none() && sort_by.is_none()
    {
        jobs.get() - 1
    } else {
        (jobs.get() / 3).clamp(1, files_count)
    };

    let parse_jobs = jobs.get() - read_jobs;

    let read_iter =
        Mutex::new(log_readers_iter(dirs.iter(), args));

    let channel_cap = read_jobs;

    let MemoryLimits {
        slot_size_bytes,
        max_memory_bytes,
        run_size_bytes,
    } = calculate_memoty_limits(
        max_mem_mb, read_jobs, parse_jobs,
    );

    let (tx, rx) = bounded::<Vec<String>>(channel_cap);

    std::thread::scope(|scope| {
        for _ in 0..read_jobs {
            let sender = tx.clone();

            let _ = scope.spawn(|| {
                let mut buffer = Buffer::new(sender, slot_size_bytes);

                loop {
                    match read_iter.lock() {
                        Ok(mut iter) => match iter.next() {
                            Some(file_reader) => {
                                drop(iter);

                                for line in
                                    file_reader.lines()
                                {
                                    match line {
                                        Ok(line) => {
                                            let line_size = line.len() + std::mem::size_of::<String>();

                                            if let Err(err) = buffer.push(line, line_size) {
                                                report_error(
                                                    String::from(
                                                        "Could not send lines that were read",
                                                    ),
                                                    Some(err.to_string()),
                                                );
                                            }
                                        },
                                        Err(err) => {
                                            report_error(String::from("Could not read file line"), Some(err.to_string()))
                                        },
                                    }
                                }
                            }
                            None => break,
                        },
                        Err(_) => break,
                    }
                }
            });
        }

        drop(tx);

        let handlers: Vec<
            ScopedJoinHandle<Vec<FileLineData>>,
        > = (0..parse_jobs)
            .map(|_| {
                scope.spawn(|| {
                    let receiver = &rx;
                    let mut written_runs: Vec<PathBuf> =
                        vec![];
                    let mut result =
                        Vec::<FileLineData>::new();
                    // let mut buffer = Buffer::new(sender, slot_size)

                    while let Ok(data) = receiver.recv() {
                        result.extend(
                            data.into_iter().filter_map(
                                |line| {
                                    handle_line(
                                        line, filter,
                                        sort_by,
                                    )
                                },
                            ),
                        )
                    }

                    result
                })
            })
            .collect();

        handlers.into_iter().map(|handler| handler.join())
        .filter_map(|result| match result {
            Ok(data) => Some(data),
            Err(_) => {
                report_error(String::from(
                    "Could not get result from thread",
                ), None);
                None
            }
        })
        .flatten()
        .collect::<Vec<FileLineData>>()
    })
}

/// Here we calculate memory limits
/// r - read_threads
/// w - parse_threads
/// M - --max-mem
/// s - slot_size_bytes - 256Kb (heuristic)
/// R - max_run_size
/// R = (M - (2*r+w) * s) / w
/// In plain words: max size of Vec<FileLineData>
/// for each parse thread (w) equals max memory size
/// minus 256Kb * (read_threads_count + channel_capacity_count + parse_threads_count)
fn calculate_memoty_limits(
    max_mem_mb: &NonZeroU8,
    read_jobs: usize,
    parse_jobs: usize,
) -> MemoryLimits {
    let bytes_in_kilobyte: usize = 1024;
    let bytes_in_megabyte: usize = 1024 * 1024;

    let max_memory_bytes =
        max_mem_mb.get() as usize * bytes_in_megabyte;

    let slot_size_bytes: usize = 256 * bytes_in_kilobyte;

    let max_run_size: usize = (max_memory_bytes
        - (2 * read_jobs + parse_jobs) * slot_size_bytes)
        / parse_jobs;

    MemoryLimits {
        slot_size_bytes,
        max_memory_bytes,
        run_size_bytes: max_run_size,
    }
}
