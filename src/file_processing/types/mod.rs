mod read_buffer;

use std::cmp::Ordering;

pub use read_buffer::ReadBuffer;

use super::sort_key::SortKey;

pub struct FileLineData {
    pub value: String,
    key: Option<SortKey>,
}

impl FileLineData {
    pub fn new(
        value: String,
        key: Option<SortKey>,
    ) -> Self {
        Self { value, key }
    }
}

impl Eq for FileLineData {}

impl PartialEq for FileLineData {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl PartialOrd for FileLineData {
    fn partial_cmp(
        &self,
        other: &Self,
    ) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FileLineData {
    fn cmp(
        &self,
        other: &Self,
    ) -> std::cmp::Ordering {
        let key_cmp = self.key.cmp(&other.key);

        if let Ordering::Equal = key_cmp {
            self.value.cmp(&other.value)
        } else {
            key_cmp
        }
    }
}
