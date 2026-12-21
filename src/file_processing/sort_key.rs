use std::{
    cmp::Ordering,
    io::{self, Read},
    sync::Arc,
};

use colored_json::Paint;
use jmespath::Variable;

use crate::{
    AppError, file_processing::traits::heap_size::HeapSize,
};

#[repr(u8)]
#[derive(Debug)]
enum Tag {
    Null = 0,
    Bool = 1,
    Num = 2,
    Str = 3,
}

impl TryFrom<u8> for Tag {
    type Error = io::Error;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Tag::Null),
            1 => Ok(Tag::Bool),
            2 => Ok(Tag::Num),
            3 => Ok(Tag::Str),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid SortKey tag",
            )),
        }
    }
}

#[derive(Debug)]
pub enum SortKey {
    Num(f64),
    String(String),
    Bool(bool),
    Null,
}

impl SortKey {
    const TAG_BYTES: usize = size_of::<u8>();
    pub const KEY_LENGTH_BYTES: usize = size_of::<u32>();
    const BOOL_BYTES: usize = size_of::<u8>();
    const NUM_BYTES: usize = size_of::<f64>();
    const STR_LEN: usize = size_of::<u32>();

    // 64Mib
    const MAX_STR_LEN: usize = 64 * 1024 * 1024;

    const MAX_KEY_LENGTH: usize =
        Self::MAX_STR_LEN + Self::TAG_BYTES + Self::STR_LEN;

    fn get_tag(&self) -> Tag {
        match self {
            SortKey::Null => Tag::Null,
            SortKey::Num(_) => Tag::Num,
            SortKey::Bool(_) => Tag::Bool,
            SortKey::String(_) => Tag::Str,
        }
    }

    pub fn key_len(&self) -> usize {
        match self {
            Self::Null => SortKey::TAG_BYTES,
            Self::Num(_) => {
                SortKey::TAG_BYTES + SortKey::NUM_BYTES
            }
            Self::String(s) => {
                SortKey::TAG_BYTES
                    + SortKey::STR_LEN
                    + s.len()
            }
            Self::Bool(_) => {
                SortKey::TAG_BYTES + SortKey::BOOL_BYTES
            }
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let key_len: usize = self.key_len();

        let mut res: Vec<u8> = Vec::with_capacity(
            SortKey::KEY_LENGTH_BYTES + key_len,
        );

        res.extend((key_len as u32).to_le_bytes());
        res.push(self.get_tag() as u8);

        match self {
            Self::Num(num) => {
                res.extend(num.to_le_bytes());
            }
            Self::String(s) => {
                res.extend((s.len() as u32).to_le_bytes());
                res.extend(s.as_bytes());
            }
            Self::Bool(b) => res.push(*b as u8),
            Self::Null => {}
        }

        res
    }

    pub fn decode(
        reader: &mut impl Read
    ) -> io::Result<Option<Self>> {
        let first_byte_buf = &mut [0u8; 1];
        let bytes_read = match reader.read(first_byte_buf) {
            Ok(bytes_read) => bytes_read,
            Err(read_err) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Could not read first key byte: {}",
                        read_err
                    ),
                ));
            }
        };

        if bytes_read == 0 {
            return Ok(None);
        }

        let mut key_len_buf =
            [0u8; SortKey::KEY_LENGTH_BYTES];

        key_len_buf[0] = first_byte_buf[0];
        if let Err(err) =
            reader.read_exact(&mut key_len_buf[1..])
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Could not read key length: {}",
                    err
                ),
            ));
        }

        let key_len =
            u32::from_le_bytes(key_len_buf) as usize;

        if key_len > SortKey::MAX_KEY_LENGTH {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Key length exceeds maximum, file format is broken",
            ));
        }

        if key_len < 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Key is empty, file format is broken",
            ));
        }

        let mut key_buf = vec![0u8; key_len];
        if let Err(err) = reader.read_exact(&mut key_buf) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Could not read key payload: {}",
                    err
                ),
            ));
        }

        Self::decode_key_buf(key_buf)
    }

    fn decode_key_buf(
        buf: Vec<u8>
    ) -> io::Result<Option<Self>> {
        let tag = Tag::try_from(buf[0])?;
        let mut key_payload = &buf[1..];

        let key: SortKey = match tag {
            Tag::Null => SortKey::Null,
            Tag::Bool => {
                let mut value_buf =
                    [0u8; SortKey::BOOL_BYTES];
                key_payload.read_exact(&mut value_buf)?;

                match value_buf[0] {
                    0 => SortKey::Bool(false),
                    1 => SortKey::Bool(true),
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "Expected boolean value, recevied u8 that is neither 0 nor 1",
                        ));
                    }
                }
            }
            Tag::Num => {
                let mut value_buf =
                    [0u8; SortKey::NUM_BYTES];

                key_payload.read_exact(&mut value_buf)?;

                let num = f64::from_le_bytes(value_buf);
                SortKey::Num(num)
            }
            Tag::Str => {
                let mut str_len_buf =
                    [0u8; SortKey::STR_LEN];
                key_payload.read_exact(&mut str_len_buf)?;

                let str_len =
                    u32::from_le_bytes(str_len_buf)
                        as usize;

                if str_len > SortKey::MAX_STR_LEN {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "String length exceeds maximum, file format is broken",
                    ));
                }

                let mut str_buf = vec![0u8; str_len];
                key_payload.read_exact(&mut str_buf)?;

                let string = match String::from_utf8(
                    str_buf,
                ) {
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

                SortKey::String(string)
            }
        };

        if !key_payload.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Key length is bigger than expected. File format broken",
            ));
        }

        Ok(Some(key))
    }
}

impl Eq for SortKey {}

impl PartialEq for SortKey {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl PartialOrd for SortKey {
    fn partial_cmp(
        &self,
        other: &Self,
    ) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortKey {
    fn cmp(
        &self,
        other: &Self,
    ) -> std::cmp::Ordering {
        match self {
            SortKey::Null => match other {
                SortKey::Null => Ordering::Equal,
                SortKey::Num(_)
                | SortKey::Bool(_)
                | SortKey::String(_) => Ordering::Less,
            },
            SortKey::Bool(val) => match other {
                SortKey::Null => Ordering::Greater,
                SortKey::Bool(val2) => val.cmp(val2),
                SortKey::Num(_) | SortKey::String(_) => {
                    Ordering::Less
                }
            },
            SortKey::Num(val) => match other {
                SortKey::Null => Ordering::Greater,
                SortKey::Bool(_) => Ordering::Greater,
                SortKey::Num(val2) => val.total_cmp(val2),
                SortKey::String(_) => Ordering::Less,
            },
            SortKey::String(val) => match other {
                SortKey::Null => Ordering::Greater,
                SortKey::Bool(_) => Ordering::Greater,
                SortKey::Num(_) => Ordering::Greater,
                SortKey::String(val2) => val.cmp(val2),
            },
        }
    }
}

impl TryFrom<Arc<Variable>> for SortKey {
    type Error = AppError;
    fn try_from(
        value: Arc<Variable>
    ) -> Result<Self, Self::Error> {
        SortKey::try_from(value.as_ref())
    }
}

impl TryFrom<&Variable> for SortKey {
    type Error = AppError;

    fn try_from(
        value: &Variable
    ) -> Result<Self, Self::Error> {
        match *value {
            Variable::Null => Ok(Self::Null),
            Variable::Bool(bool) => Ok(Self::Bool(bool)),
            Variable::Number(ref num) => {
                let as_f64 = num.as_f64();
                match as_f64 {
                    Some(num) => Ok(Self::Num(num)),
                    None => {
                        Err(AppError::InvalidSortingKey(
                            format!(
                                "received number {} that cannot be converted to f64",
                                num
                            ),
                        ))
                    }
                }
            }
            Variable::Array(ref arr) => {
                Err(AppError::InvalidSortingKey(format!(
                    "arrays are not valid for sorting. Received: {:?}",
                    arr
                )))
            }
            Variable::Object(ref obj) => {
                Err(AppError::InvalidSortingKey(format!(
                    "objects are not valid for sorting. Received: {:?}",
                    obj
                )))
            }
            Variable::String(ref str) => {
                Ok(Self::String(str.to_owned()))
            }
            Variable::Expref(ref expr) => {
                Err(AppError::InvalidSortingKey(format!(
                    "expressions are not valid for sorting. Received: {:?}",
                    expr
                )))
            }
        }
    }
}

impl HeapSize for SortKey {
    fn heap_size(&self) -> usize {
        if let SortKey::String(s) = self {
            s.capacity()
        } else {
            0
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn key_len_calculates_correctly_for_null() {
        let key = SortKey::Null;

        assert_eq!(key.key_len(), 1)
    }

    #[test]
    fn key_len_calculates_correctly_for_bool() {
        let key = SortKey::Bool(true);

        assert_eq!(key.key_len(), 2)
    }

    #[test]
    fn key_len_calculates_correctly_for_num() {
        let key = SortKey::Num(10.0);

        assert_eq!(key.key_len(), 9)
    }

    #[test]
    fn key_len_calculates_correctly_for_string() {
        let key = SortKey::String(String::from("Hello"));

        assert_eq!(key.key_len(), 10)
    }

    #[test]
    fn null_key_is_encoded_properly() {
        let key = SortKey::Null;
        assert_eq!(
            key.encode(),
            vec![0x01, 0x00, 0x00, 0x00, 0x00]
        )
    }

    #[test]
    fn num_key_is_encoded_properly() {
        let num: f64 = 10.0;
        let key = SortKey::Num(num);

        let mut vec: Vec<u8> = Vec::new();

        // Key length
        vec.extend(vec![0x09, 0x00, 0x00, 0x00]);
        // Tag
        vec.extend(vec![0x02]);
        // Num as bytes
        vec.extend(num.to_le_bytes());

        assert_eq!(key.encode(), vec)
    }

    #[test]
    fn bool_key_is_encoded_properly() {
        let b: bool = true;
        let key = SortKey::Bool(b);

        let mut vec: Vec<u8> = Vec::new();

        // Key length
        vec.extend(vec![0x02, 0x00, 0x00, 0x00]);
        // Tag
        vec.extend(vec![0x01]);
        // Bool as bytes
        vec.push(b as u8);

        assert_eq!(key.encode(), vec)
    }

    #[test]
    fn string_key_is_encoded_properly() {
        let string = String::from("Hello World");
        let key = SortKey::String(string.to_owned());

        let mut vec: Vec<u8> = Vec::new();

        let key_len = string.len() as u32 + 1 + 4;

        // Key length
        vec.extend(key_len.to_le_bytes());
        // Tag
        vec.extend(vec![0x03]);
        // String length prefix
        vec.extend((string.len() as u32).to_le_bytes());
        // String as bytes
        vec.extend(string.as_bytes());

        assert_eq!(key.encode(), vec)
    }

    #[test]
    fn null_key_is_decoded_properly() {
        let key = SortKey::Null;
        let encoded_data =
            vec![0x01, 0x00, 0x00, 0x00, 0x00];

        assert_eq!(
            SortKey::decode(&mut encoded_data.as_slice())
                .unwrap(),
            Some(key),
        )
    }

    #[test]
    fn num_key_is_decoded_properly() {
        let num: f64 = 10.0;
        let key = SortKey::Num(num);

        let mut vec: Vec<u8> = Vec::new();

        // Key length
        vec.extend(vec![0x09, 0x00, 0x00, 0x00]);
        // Tag
        vec.extend(vec![0x02]);
        // Num as bytes
        vec.extend(num.to_le_bytes());

        assert_eq!(
            SortKey::decode(&mut vec.as_slice()).unwrap(),
            Some(key)
        )
    }

    #[test]
    fn bool_key_is_decoded_properly() {
        let b: bool = true;
        let key = SortKey::Bool(b);

        let mut vec: Vec<u8> = Vec::new();

        // Key length
        vec.extend(vec![0x02, 0x00, 0x00, 0x00]);
        // Tag
        vec.extend(vec![0x01]);
        // Bool as bytes
        vec.push(b as u8);

        assert_eq!(
            SortKey::decode(&mut vec.as_slice()).unwrap(),
            Some(key)
        )
    }

    #[test]
    fn string_key_is_decoded_properly() {
        let string = String::from("Hello World");
        let key = SortKey::String(string.to_owned());

        let mut vec: Vec<u8> = Vec::new();

        let key_len = string.len() as u32 + 1 + 4;

        // Key length
        vec.extend(key_len.to_le_bytes());
        // Tag
        vec.extend(vec![0x03]);
        // String length prefix
        vec.extend((string.len() as u32).to_le_bytes());
        // String as bytes
        vec.extend(string.as_bytes());

        assert_eq!(
            SortKey::decode(&mut vec.as_slice()).unwrap(),
            Some(key)
        )
    }

    #[test]
    fn empty_string_key_is_encoded_and_decoded_properly() {
        let string = String::from("");
        let key = SortKey::String(string.to_owned());
        let encoded = key.encode();

        assert_eq!(
            SortKey::decode(&mut encoded.as_slice())
                .unwrap(),
            Some(key)
        )
    }

    #[test]
    fn zero_num_key_is_encoded_and_decoded_properly() {
        let key = SortKey::Num(0.0);
        let encoded = key.encode();

        assert_eq!(
            SortKey::decode(&mut encoded.as_slice())
                .unwrap(),
            Some(key)
        )
    }

    #[test]
    #[should_panic(expected = "Invalid SortKey tag")]
    fn malformed_tag_panics() {
        let b: bool = true;
        let key = SortKey::Bool(b);

        let mut vec: Vec<u8> = Vec::new();

        // Key length
        vec.extend(vec![0x02, 0x00, 0x00, 0x00]);
        // Tag
        vec.extend(vec![0x07]);
        // Bool as bytes
        vec.push(5 as u8);

        assert_eq!(
            SortKey::decode(&mut vec.as_slice()).unwrap(),
            Some(key)
        )
    }

    #[test]
    #[should_panic(
        expected = "Expected boolean value, recevied u8 that is neither 0 nor 1"
    )]
    fn bool_key_with_strange_value_decode_panics() {
        let b: bool = true;
        let key = SortKey::Bool(b);

        let mut vec: Vec<u8> = Vec::new();

        // Key length
        vec.extend(vec![0x02, 0x00, 0x00, 0x00]);
        // Tag
        vec.extend(vec![0x01]);
        // Bool as bytes
        vec.push(5 as u8);

        assert_eq!(
            SortKey::decode(&mut vec.as_slice()).unwrap(),
            Some(key)
        )
    }

    #[test]
    fn empty_reader_produces_none() {
        let vec: Vec<u8> = Vec::new();

        assert_eq!(
            SortKey::decode(&mut vec.as_slice()).unwrap(),
            None
        )
    }
}
