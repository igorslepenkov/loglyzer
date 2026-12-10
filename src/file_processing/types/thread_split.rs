use std::num::{NonZeroU8, NonZeroUsize};

use super::super::sort_key::SortKey;

pub type FileLineData = (String, Option<SortKey>);

#[derive(Debug, Default)]
pub struct ThreadsSplitInput {
    pub plain_files: u64,
    pub plain_bytes: u64,
    pub gz_files: u64,
    pub gz_bytes: u64,
}

#[derive(PartialEq, Debug)]
pub struct ThreadsSplitConfig {
    /// Num of threads dedicated to reading file lines
    pub read: NonZeroUsize,

    /// Num of threads dedicated to parsing, filtering
    /// and computing sort keys for log lines
    pub parse: NonZeroUsize,
}

impl Default for ThreadsSplitConfig {
    fn default() -> Self {
        Self {
            read: NonZeroUsize::MIN,
            parse: NonZeroUsize::MIN,
        }
    }
}

impl ThreadsSplitConfig {
    /// We assume, that reading compressed file line
    /// takes approximately 3 times more work
    /// than plain file line read
    const DECOMPRESSION_TIME_EFFICIENCY: NonZeroU8 =
        NonZeroU8::new(3).unwrap();

    /// We assume, that parsing takes
    /// approximately 3 times more work
    /// than plain file line read
    const PARSE_TIME_EFFICIENCY: NonZeroU8 =
        NonZeroU8::new(3).unwrap();

    /// Approximate and common INTEGER value
    /// for files compressed with gzip (~3.34)
    const DEFAULT_GZ_RATIO: NonZeroU8 =
        NonZeroU8::new(3).unwrap();

    pub fn new(
        read: NonZeroUsize,
        parse: NonZeroUsize,
    ) -> Self {
        Self { read, parse }
    }

    /// Splits available jobs based on heuristic
    ///
    /// Calculated from plain files bytes count,
    /// compressed files bytes count, available number
    /// of threads (--jobs) and gz_ratio (compression coefficient)
    ///
    /// # Panics
    /// If jobs == 1
    ///
    /// # Returns
    ///
    /// ThreadsSplitConfig {read, parse}
    ///
    /// read - Num of threads dedicated to reading file lines
    /// parse - Num of threads dedicated to parsing, filtering
    /// and computing sort keys for log lines
    pub fn calculate_from(
        input: ThreadsSplitInput,
        jobs: &NonZeroUsize,
        gz_ratio: &Option<NonZeroU8>,
    ) -> Self {
        let ThreadsSplitInput {
            plain_bytes,
            gz_bytes,
            plain_files,
            gz_files,
        } = input;

        if jobs.get() == 1 {
            panic!(
                "You should not try to split threads if only 1 thread available!"
            );
        }

        // Will result to total_weight == 0
        // and `devide by zero` problem
        // If there is nothing to read and parse that should not be a problem
        // but still it is better to explicitly return something here
        // Since jobs > 1 minimal value is 2
        // that means we can safely return read: 1, parse: 1 in this case
        if plain_bytes == 0 && gz_bytes == 0 {
            return Self::default();
        }

        let compression_coefficient =
            gz_ratio.unwrap_or(Self::DEFAULT_GZ_RATIO);

        let approximate_decompressed_bytes =
            compression_coefficient.get() as u128
                * gz_bytes as u128;

        let weight_read: u128 = plain_bytes as u128
            + approximate_decompressed_bytes
                * Self::DECOMPRESSION_TIME_EFFICIENCY.get()
                    as u128;

        let weight_parse: u128 = (plain_bytes as u128
            + approximate_decompressed_bytes)
            * Self::PARSE_TIME_EFFICIENCY.get() as u128;

        let total_weight: u128 = weight_read + weight_parse;

        let total_files = plain_files + gz_files;

        let numerator = jobs.get() as u128 * weight_read;
        let rounded_read: u128 = (2 * numerator
            + total_weight)
            / (2 * total_weight);

        let read_threads: u128 = (total_files as u128)
            .min(rounded_read)
            .clamp(1, (jobs.get() - 1) as u128);
        let parse_threads =
            jobs.get() as u128 - read_threads;

        Self::new(
            NonZeroUsize::new(
                usize::try_from(read_threads)
                    .expect("Clamped"),
            )
            .unwrap(),
            NonZeroUsize::new(
                usize::try_from(parse_threads)
                    .expect("Clamped"),
            )
            .unwrap(),
        )
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn jobs_are_splitted_correctly_for_simple_case_plain_bytes_prevailing()
     {
        let input = ThreadsSplitInput {
            plain_files: 10,
            plain_bytes: 1000000,
            gz_files: 15,
            gz_bytes: 10000,
        };

        let jobs = NonZeroUsize::new(10).unwrap();
        let gz_ratio = Some(NonZeroU8::new(5).unwrap());

        let split_config =
            ThreadsSplitConfig::calculate_from(
                input, &jobs, &gz_ratio,
            );

        assert_eq!(
            split_config,
            ThreadsSplitConfig {
                read: NonZeroUsize::new(3).unwrap(),
                parse: NonZeroUsize::new(7).unwrap()
            }
        )
    }

    #[test]
    fn jobs_are_splitted_correctly_for_simple_case_gz_bytes_prevailing()
     {
        let input = ThreadsSplitInput {
            plain_files: 3,
            plain_bytes: 1_000_000,
            gz_files: 15,
            gz_bytes: 50_000_000,
        };

        let jobs = NonZeroUsize::new(10).unwrap();
        let gz_ratio = Some(NonZeroU8::new(5).unwrap());

        let split_config =
            ThreadsSplitConfig::calculate_from(
                input, &jobs, &gz_ratio,
            );

        assert_eq!(
            split_config,
            ThreadsSplitConfig {
                read: NonZeroUsize::new(5).unwrap(),
                parse: NonZeroUsize::new(5).unwrap()
            }
        )
    }

    #[test]
    fn jobs_are_splitted_correctly_despite_really_huge_input_without_overflow()
     {
        let input = ThreadsSplitInput {
            plain_files: 3000,
            plain_bytes: 1000000000000000000,
            gz_files: 5000,
            gz_bytes: 5000000000000000000,
        };

        let jobs = NonZeroUsize::new(10).unwrap();
        let gz_ratio = Some(NonZeroU8::new(5).unwrap());

        let split_config =
            ThreadsSplitConfig::calculate_from(
                input, &jobs, &gz_ratio,
            );

        assert_eq!(
            split_config,
            ThreadsSplitConfig {
                read: NonZeroUsize::new(5).unwrap(),
                parse: NonZeroUsize::new(5).unwrap()
            }
        )
    }

    #[test]
    fn jobs_are_splitted_correctly_despite_small_input() {
        let input = ThreadsSplitInput {
            plain_files: 0,
            plain_bytes: 0,
            gz_files: 0,
            gz_bytes: 0,
        };

        let jobs = NonZeroUsize::new(10).unwrap();
        let gz_ratio = Some(NonZeroU8::new(5).unwrap());

        let split_config =
            ThreadsSplitConfig::calculate_from(
                input, &jobs, &gz_ratio,
            );

        assert_eq!(
            split_config,
            ThreadsSplitConfig {
                read: NonZeroUsize::new(1).unwrap(),
                parse: NonZeroUsize::new(1).unwrap()
            }
        )
    }

    #[test]
    #[should_panic(
        expected = "You should not try to split threads if only 1 thread available!"
    )]
    fn should_panic_with_one_job() {
        let input = ThreadsSplitInput {
            plain_files: 3000,
            plain_bytes: 1000000000000000000,
            gz_files: 5000,
            gz_bytes: 5000000000000000000,
        };

        let jobs = NonZeroUsize::new(1).unwrap();
        let gz_ratio = Some(NonZeroU8::new(5).unwrap());

        let _ = ThreadsSplitConfig::calculate_from(
            input, &jobs, &gz_ratio,
        );
    }

    #[test]
    fn split_is_always_valid_for_any_jobs_and_extreme_inputs()
     {
        for jobs in 2..=64 {
            for (p, d, r) in [
                (1u64, 0u64, 1u8),
                (0, 1, 255),
                (u64::MAX, 0, 1),
                (0, u64::MAX, 255),
                (u64::MAX, u64::MAX, 255),
                (1, u64::MAX, 1),
            ] {
                let input = ThreadsSplitInput {
                    plain_files: 1,
                    plain_bytes: p,
                    gz_files: 1,
                    gz_bytes: d,
                };
                let jobs = NonZeroUsize::new(jobs).unwrap();
                let ratio =
                    Some(NonZeroU8::new(r).unwrap());

                let c = ThreadsSplitConfig::calculate_from(
                    input, &jobs, &ratio,
                );

                assert_eq!(
                    c.read.get() + c.parse.get(),
                    jobs.get()
                );
            }
        }
    }

    #[test]
    fn split_never_returns_zero_read_threads() {
        let input = ThreadsSplitInput {
            plain_files: 0,
            plain_bytes: 1024,
            gz_files: 0,
            gz_bytes: 0,
        };

        let jobs = NonZeroUsize::new(8).unwrap();

        let cfg = ThreadsSplitConfig::calculate_from(
            input, &jobs, &None,
        );

        assert_eq!(cfg.read.get() + cfg.parse.get(), 8);
    }
}
