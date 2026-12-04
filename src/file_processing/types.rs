pub type FileLineData =
    (String, Option<super::sort_key::SortKey>);

pub struct ThreadsSplitConfig {
    read: usize,
    parse: usize,
}
