use std::io::BufRead;
use std::ops::{Div, Mul};
use std::thread::ScopedJoinHandle;
use std::{fs, sync::Mutex};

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
        ..
    } = args;

    let dirs_iter = dirs.clone().into_iter();

    let threads_config = split_jobs(
        dirs_iter.filter_map(|dir_path| {
            fs::read_dir(dir_path).ok()
        }),
        args,
    );

    let read_iter =
        Mutex::new(log_readers_iter(dirs.iter(), args));

    let channel_cap = threads_config.read;
    let total_mem_slots: usize = channel_cap.get()
        + threads_config.read.get()
        + threads_config.parse.get();

    let bytes_in_megabyte: usize = 1024 * 1024;
    let slot_size_bytes = (max_mem_mb.get() as usize)
        .mul(bytes_in_megabyte)
        .div(total_mem_slots);

    let (tx, rx) =
        bounded::<Vec<String>>(channel_cap.get());

    std::thread::scope(|scope| {
        for _ in 0..threads_config.read.get() {
            let sender = tx.clone();

            let _ = scope.spawn(|| {
                let mut buffer = ReadBuffer::new(sender, slot_size_bytes);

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
        > = (0..threads_config.parse.get())
            .map(|_| {
                scope.spawn(|| {
                    let receiver = &rx;
                    let mut result =
                        Vec::<FileLineData>::new();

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
