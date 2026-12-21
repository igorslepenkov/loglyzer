use std::{
    cmp::Ordering,
    fmt::Display,
    io::{self, Read},
};

use crate::{
    AppError,
    file_processing::{
        sort_key::SortKey, traits::heap_size::HeapSize,
    },
};

#[derive(Debug)]
pub struct FileLineData {
    pub value: String,
    key: Option<SortKey>,
}

impl FileLineData {
    // 64Mib
    const MAX_STR_LEN: usize = 64 * 1024 * 1024;
    const STR_LEN: usize = size_of::<u32>();
    const KEY_LEN: usize = size_of::<u32>();

    pub fn new(
        value: String,
        key: Option<SortKey>,
    ) -> Result<Self, AppError> {
        if value.len() > FileLineData::MAX_STR_LEN {
            return Err(AppError::InvalidLineSize);
        }

        Ok(Self { value, key })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf_len: usize = FileLineData::STR_LEN;
        let value_len = self.value.len();

        buf_len += value_len;

        match &self.key {
            Some(key) => {
                buf_len += key.key_len()
                    + SortKey::KEY_LENGTH_BYTES;

                let mut buf = Vec::with_capacity(buf_len);
                buf.extend(
                    (value_len as u32).to_le_bytes(),
                );
                buf.extend(self.value.bytes());
                buf.extend(key.encode());

                buf
            }
            None => {
                let mut buf = Vec::with_capacity(buf_len);
                buf.extend(
                    (value_len as u32).to_le_bytes(),
                );
                buf.extend(self.value.as_bytes());
                buf.extend(0u32.to_le_bytes());

                buf
            }
        }
    }

    pub fn decode(
        reader: &mut impl Read
    ) -> io::Result<Option<Self>> {
        let first_byte_buf = &mut [0u8; 1];
        let bytes_read = reader.read(first_byte_buf)?;
        if bytes_read == 0 {
            return Ok(None);
        }

        let mut value_len_buf =
            [0u8; FileLineData::STR_LEN];
        value_len_buf[0] = first_byte_buf[0];
        reader.read_exact(&mut value_len_buf[1..])?;

        let value_len = u32::from_le_bytes(value_len_buf);
        if value_len as usize > FileLineData::MAX_STR_LEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Key length exceeds maximum, file format is broken",
            ));
        }

        let mut value_buf = vec![0u8; value_len as usize];
        reader.read_exact(&mut value_buf)?;

        let value = match String::from_utf8(value_buf) {
            Ok(string) => string,
            Err(err) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Could not read UTF-8 string from file. Reason: {}",
                        err
                    ),
                ));
            }
        };

        let mut key_len_buf = [0u8; FileLineData::KEY_LEN];
        reader.read_exact(&mut key_len_buf)?;

        let key: Option<SortKey> = match u32::from_le_bytes(
            key_len_buf,
        ) {
            0 => None,
            num => {
                let mut chain_reader = key_len_buf
                    .chain(reader.take(num as u64));

                match SortKey::decode(&mut chain_reader)? {
                    Some(key) => Some(key),
                    None => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "Could not read sort key where it should have been present",
                        ));
                    }
                }
            }
        };

        Ok(Some(FileLineData { value, key }))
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

impl HeapSize for FileLineData {
    fn heap_size(&self) -> usize {
        let mut result: usize = 0;

        result += self.value.capacity();

        if let Some(key) = &self.key {
            result += key.heap_size();
        }

        result
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn file_line_data_without_key_encoded() {
        let string = "line".to_string();
        let data =
            FileLineData::new(string.to_owned(), None)
                .unwrap();

        let mut vec: Vec<u8> = vec![];
        vec.extend((string.len() as u32).to_le_bytes());
        vec.extend(string.bytes());
        vec.extend(0u32.to_le_bytes());

        assert_eq!(data.encode(), vec)
    }

    #[test]
    fn file_line_data_with_key_encoded() {
        let string = "line".to_string();

        let sort_key = SortKey::Null;
        let sort_key_encoded = sort_key.encode();

        let data = FileLineData::new(
            string.to_owned(),
            Some(sort_key),
        )
        .unwrap();

        let mut vec: Vec<u8> = vec![];
        vec.extend((string.len() as u32).to_le_bytes());
        vec.extend(string.bytes());
        vec.extend(sort_key_encoded);

        assert_eq!(data.encode(), vec)
    }

    #[test]
    fn file_line_data_decoded() {
        let string = "line".to_string();
        let string_len = string.len();
        let string_bytes = string.bytes();

        let sort_key = SortKey::Null;
        let sort_key_encoded = sort_key.encode();

        let data = FileLineData::new(
            string.to_owned(),
            Some(sort_key),
        )
        .unwrap();

        let mut vec: Vec<u8> = vec![];
        vec.extend((string_len as u32).to_le_bytes());
        vec.extend(string_bytes);
        vec.extend(sort_key_encoded);

        assert_eq!(
            FileLineData::decode(&mut vec.as_slice())
                .unwrap()
                .unwrap(),
            data
        )
    }

    #[test]
    fn file_line_data_with_long_key_decoded() {
        let string = "line".to_string();
        let string_len = string.len();
        let string_bytes = string.as_bytes();

        let sort_key = SortKey::String(string.to_owned());
        let sort_key_encoded = sort_key.encode();

        let data = FileLineData::new(
            string.to_owned(),
            Some(sort_key),
        )
        .unwrap();

        let mut vec: Vec<u8> = vec![];
        vec.extend((string_len as u32).to_le_bytes());
        vec.extend(string_bytes);
        vec.extend(sort_key_encoded);

        assert_eq!(
            FileLineData::decode(&mut vec.as_slice())
                .unwrap()
                .unwrap(),
            data
        )
    }

    #[test]
    fn file_line_data_without_key_decoded() {
        let string = "line".to_string();
        let string_len = string.len();
        let string_bytes = string.bytes();

        let data =
            FileLineData::new(string.to_owned(), None)
                .unwrap();

        let mut vec: Vec<u8> = vec![];
        vec.extend((string_len as u32).to_le_bytes());
        vec.extend(string_bytes);
        vec.extend(0u32.to_le_bytes());

        assert_eq!(
            FileLineData::decode(&mut vec.as_slice())
                .unwrap()
                .unwrap(),
            data
        )
    }

    #[test]
    fn joined_lines_decoded_properly() {
        let line1 = FileLineData::new(
            "line 1".to_string(),
            Some(SortKey::Null),
        )
        .unwrap();

        let line2 = FileLineData::new(
            "line 2".to_string(),
            Some(SortKey::Bool(true)),
        )
        .unwrap();

        let line3 = FileLineData::new(
            "line 3".to_string(),
            Some(SortKey::Num(64.0)),
        )
        .unwrap();

        let line4 = FileLineData::new(
            "line 4".to_string(),
            Some(SortKey::String(
                "Very very very long line".to_string(),
            )),
        )
        .unwrap();

        let data: Vec<FileLineData> =
            vec![line1, line2, line3, line4];

        let joined: Vec<u8> = data
            .iter()
            .map(|line| line.encode())
            .flatten()
            .collect();

        let mut iter = joined.as_slice();
        let mut res: Vec<FileLineData> = vec![];
        while let Some(line) =
            FileLineData::decode(&mut iter).unwrap()
        {
            res.push(line);
        }

        assert!(iter.is_empty(), "Buffer should be empty!");
        assert_eq!(
            data, res,
            "Source vec and result vec should be equal"
        );
    }
}
