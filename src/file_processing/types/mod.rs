mod read_buffer;

pub use read_buffer::ReadBuffer;

pub type FileLineData =
    (String, Option<super::sort_key::SortKey>);
