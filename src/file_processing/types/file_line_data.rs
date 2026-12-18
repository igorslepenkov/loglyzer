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
    report_error,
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

    pub fn new(
        value: impl Display,
        key: Option<SortKey>,
    ) -> Result<Self, AppError> {
        let string = value.to_string();

        if string.len() > FileLineData::MAX_STR_LEN {
            return Err(AppError::InvalidLineSize);
        }

        Ok(Self { value: string, key })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf_len: usize = FileLineData::STR_LEN;
        let value_len = self.value.len();

        buf_len += value_len;

        match &self.key {
            Some(key) => {
                buf_len += key.key_len();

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
        mut reader: impl Read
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
                        err.to_string()
                    ),
                ));
            }
        };

        let key = SortKey::decode(&mut reader)?;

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
            FileLineData::new(&string, None).unwrap();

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

        let data =
            FileLineData::new(&string, Some(sort_key))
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

        let sort_key = SortKey::Null;
        let sort_key_encoded = sort_key.encode();

        let data =
            FileLineData::new(&string, Some(sort_key))
                .unwrap();

        let mut vec: Vec<u8> = vec![];
        vec.extend((string.len() as u32).to_le_bytes());
        vec.extend(string.bytes());
        vec.extend(sort_key_encoded);

        assert_eq!(
            FileLineData::decode(vec.as_slice())
                .unwrap()
                .unwrap(),
            data
        )
    }
}
