use std::{
    fs::{self, DirEntry, ReadDir},
    path::PathBuf,
};

use crate::report_error;

#[must_use = "iterator adapters are lazy and do nothing unless consumed"]
pub struct Walk<I>
where
    I: Iterator<Item = ReadDir> + Send,
{
    stack: Vec<I::Item>,
    parent: I,
}

impl<I: Iterator<Item = ReadDir> + Send> Iterator
    for Walk<I>
{
    type Item = PathBuf;

    fn next(&mut self) -> Option<Self::Item> {
        let parent = &mut self.parent;

        loop {
            if self.stack.is_empty() {
                self.stack.push(parent.next()?);
            } else {
                match self.stack.last_mut().unwrap().next()
                {
                    Some(fetch_res) => match fetch_res {
                        Ok(dir) => {
                            match process_dir_entry(
                                dir,
                                &mut self.stack,
                            ) {
                                Some(file) => {
                                    return Some(file);
                                }
                                None => continue,
                            }
                        }
                        Err(err) => {
                            report_error(
                                String::from(
                                    "Could not fetch next entry",
                                ),
                                Some(err.to_string()),
                            );
                            continue;
                        }
                    },
                    None => {
                        self.stack.pop();
                        continue;
                    }
                }
            }
        }
    }
}

fn process_dir_entry(
    entry: DirEntry,
    stack: &mut Vec<ReadDir>,
) -> Option<PathBuf> {
    match entry.file_type() {
        Ok(file_type) => {
            if file_type.is_file() {
                Some(entry.path())
            } else if file_type.is_dir() {
                let dir_read_res =
                    fs::read_dir(entry.path());
                match dir_read_res {
                    Ok(dir) => {
                        stack.push(dir);
                        None
                    }
                    Err(err) => {
                        report_error(
                            String::from(
                                "Could not read dir",
                            ),
                            Some(err.to_string()),
                        );
                        None
                    }
                }
            } else {
                None
            }
        }
        Err(err) => {
            report_error(
                String::from(
                    "Could not read entry file type",
                ),
                Some(err.to_string()),
            );
            None
        }
    }
}

impl<I: Iterator<Item = ReadDir> + Send> Walk<I> {
    fn new(parent: I) -> Self {
        Self {
            parent,
            stack: Vec::new(),
        }
    }
}

/// Implements recursive walk of the ReadDir iterators
///
/// Yields PathBuf for all entries with file_type.is_file()
/// inside directory (with all its subdirectories)
///
/// # Examples
/// ```no_run
/// use std::fs;
/// use loglyzer::iter::adapters::Walkable;
///
/// let mut dir_iter = vec!["/path1", "/path2", "/path3"]
///     .into_iter()
///     .filter_map(|path| fs::read_dir(path).ok())
///     .walk();
///
/// let next = dir_iter.next();
/// ```
pub trait Walkable:
    Iterator<Item = ReadDir> + Sized + Send
{
    fn walk(self) -> Walk<Self>;
}

impl<I: Iterator<Item = ReadDir> + Send> Walkable for I {
    fn walk(self) -> Walk<Self> {
        Walk::new(self)
    }
}
