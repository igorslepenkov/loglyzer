use std::{
    fs::{self, DirEntry, ReadDir},
    path::PathBuf,
};

use crate::report_error;

#[must_use = "iterator adapters are lazy and do nothing unless consumed"]
pub struct Walk<I>
where
    I: Iterator<Item = ReadDir>,
{
    stack: Vec<I::Item>,
    parent: I,
}

impl<I: Iterator<Item = ReadDir>> Iterator for Walk<I> {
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

impl<I: Iterator<Item = ReadDir>> Walk<I> {
    fn new(parent: I) -> Self {
        Self {
            parent,
            stack: Vec::new(),
        }
    }
}

/// Implements fixed-size batching
/// of the iterator
///
/// Last batch could be shorter than `size`,
/// if parent iterator is empty this iterator
/// yields nothing
///
/// # Panics
/// If `size` == 0
///
/// # Examples
/// ```
/// let batches: Vec<_> = (1..=5).chunks(2).collect();
/// assert_eq!(batches, vec![vec![1, 2], vec![3, 4], vec![5]]);
/// ```

pub trait Walkable:
    Iterator<Item = ReadDir> + Sized
{
    fn walk(self) -> Walk<Self>;
}

// impl<I: Iterator> Chunked for I {
//     fn chunks(
//         self,
//         size: usize,
//     ) -> Chunks<Self> {
//         Chunks::new(self, size)
//     }
// }

// #[cfg(test)]
// mod tests {
//     use super::*;
//
//     #[test]
//     fn chunks_produced_correctly() {
//         let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
//         let mut iter = data.into_iter().chunks(2);
//
//         let first_chunk = iter.next();
//         assert_eq!(first_chunk, Some(vec![1, 2]));
//
//         let last_chunk: Option<Vec<i32>> = iter.last();
//         assert_eq!(last_chunk, Some(vec![9]))
//     }
//
//     #[test]
//     fn chunks_produced_correctly_with_n_bigger_than_length()
//     {
//         let data: Vec<i32> = vec![1, 2, 3];
//         let mut iter = data.into_iter().chunks(2000);
//
//         let mut chunk = iter.next();
//         assert_eq!(chunk, Some(vec![1, 2, 3]));
//
//         chunk = iter.next();
//         assert_eq!(chunk, None);
//     }
//
//     #[test]
//     fn size_hint_returns_correct_value() {
//         let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
//         let mut iter = data.into_iter().chunks(2);
//
//         let mut size_hint = iter.size_hint();
//         assert_eq!(size_hint, (5, Some(5)));
//
//         let _ = iter.next();
//         size_hint = iter.size_hint();
//         assert_eq!(size_hint, (4, Some(4)));
//
//         let _ = iter.next();
//         let _ = iter.next();
//
//         size_hint = iter.size_hint();
//         assert_eq!(size_hint, (2, Some(2)));
//
//         let _ = iter.next();
//         let _ = iter.next();
//
//         size_hint = iter.size_hint();
//         assert_eq!(size_hint, (0, Some(0)));
//     }
//
//     #[test]
//     fn size_hint_returns_correct_value_for_flatten() {
//         let data = vec![
//             vec![1, 2],
//             vec![3, 4],
//             vec![5, 6],
//             vec![7, 8],
//             vec![9],
//         ];
//
//         let iter = data.into_iter().flatten();
//         let hint = iter.size_hint();
//
//         let iter = iter.chunks(2);
//         let size_hint = iter.size_hint();
//
//         assert_eq!(size_hint, (hint.0, hint.1));
//     }
//
//     #[test]
//     fn size_hint_returns_correct_value_for_filter() {
//         let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
//
//         let iter =
//             data.into_iter().filter(|item| item % 2 == 0);
//         let hint = iter.size_hint();
//
//         let iter = iter.chunks(2);
//         let size_hint = iter.size_hint();
//
//         assert_eq!(size_hint, (hint.0, Some(5)));
//     }
//
//     #[test]
//     #[should_panic(
//         expected = "Chunks size should not be 0"
//     )]
//     fn null_size_chunks_panic() {
//         let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
//         let _ = data.into_iter().chunks(0);
//     }
// }
