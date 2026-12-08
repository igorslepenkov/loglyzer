use std::num::NonZeroUsize;

#[must_use = "iterator adapters are lazy and do nothing unless consumed"]
pub struct Chunks<I>
where
    I: Iterator,
{
    parent: I,
    size: NonZeroUsize,
}

impl<I: Iterator> Iterator for Chunks<I> {
    type Item = Vec<I::Item>;

    fn next(&mut self) -> Option<Self::Item> {
        let parent = &mut self.parent;

        let chunk: Self::Item =
            parent.take(self.size.get()).collect();
        if chunk.is_empty() {
            return None;
        }

        Some(chunk)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (lower_bound, upper_bound) =
            self.parent.size_hint();

        let chunks_lower_bound = lower_bound / self.size
            + (lower_bound % self.size != 0) as usize;

        match upper_bound {
            Some(upper_bound) => (
                chunks_lower_bound,
                Some(
                    upper_bound / self.size
                        + (upper_bound % self.size != 0)
                            as usize,
                ),
            ),
            None => (chunks_lower_bound, None),
        }
    }
}

impl<I: Iterator> Chunks<I> {
    fn new(
        parent: I,
        size: usize,
    ) -> Self {
        Self {
            parent,
            size: NonZeroUsize::try_from(size)
                .expect("Chunks size should not be 0"),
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
/// let vec = vec![1, 2, 3, 4, 5];
/// let batches: Vec<_> = vec.chunks(2).collect();
/// assert_eq!(batches, vec![vec![1, 2], vec![3, 4], vec![5]]);
/// ```
pub trait Chunkable: Iterator + Sized {
    fn chunks(
        self,
        size: usize,
    ) -> Chunks<Self>;
}

impl<I: Iterator> Chunkable for I {
    fn chunks(
        self,
        size: usize,
    ) -> Chunks<Self> {
        Chunks::new(self, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_produced_correctly() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        let mut iter = data.into_iter().chunks(2);

        let first_chunk = iter.next();
        assert_eq!(first_chunk, Some(vec![1, 2]));

        let last_chunk: Option<Vec<i32>> = iter.last();
        assert_eq!(last_chunk, Some(vec![9]))
    }

    #[test]
    fn chunks_produced_correctly_with_n_bigger_than_length()
    {
        let data: Vec<i32> = vec![1, 2, 3];
        let mut iter = data.into_iter().chunks(2000);

        let mut chunk = iter.next();
        assert_eq!(chunk, Some(vec![1, 2, 3]));

        chunk = iter.next();
        assert_eq!(chunk, None);
    }

    #[test]
    fn size_hint_returns_correct_value() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        let mut iter = data.into_iter().chunks(2);

        let mut size_hint = iter.size_hint();
        assert_eq!(size_hint, (5, Some(5)));

        let _ = iter.next();
        size_hint = iter.size_hint();
        assert_eq!(size_hint, (4, Some(4)));

        let _ = iter.next();
        let _ = iter.next();

        size_hint = iter.size_hint();
        assert_eq!(size_hint, (2, Some(2)));

        let _ = iter.next();
        let _ = iter.next();

        size_hint = iter.size_hint();
        assert_eq!(size_hint, (0, Some(0)));
    }

    #[test]
    fn size_hint_returns_correct_value_for_flatten() {
        let data = vec![
            vec![1, 2],
            vec![3, 4],
            vec![5, 6],
            vec![7, 8],
            vec![9],
        ];

        let iter = data.into_iter().flatten();
        let hint = iter.size_hint();

        let iter = iter.chunks(2);
        let size_hint = iter.size_hint();

        assert_eq!(size_hint, (hint.0, hint.1));
    }

    #[test]
    fn size_hint_returns_correct_value_for_filter() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];

        let iter =
            data.into_iter().filter(|item| item % 2 == 0);
        let hint = iter.size_hint();

        let iter = iter.chunks(2);
        let size_hint = iter.size_hint();

        assert_eq!(size_hint, (hint.0, Some(5)));
    }

    #[test]
    #[should_panic(
        expected = "Chunks size should not be 0"
    )]
    fn null_size_chunks_panic() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        let _ = data.into_iter().chunks(0);
    }
}
