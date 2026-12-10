use crossbeam::channel::{SendError, Sender};

use crate::report_error;

#[derive(Debug)]
pub struct ReadBuffer<T: Send> {
    sender: Sender<Vec<T>>,
    buffer_size: usize,
    buffer: Vec<T>,
    slot_size: usize,
}

impl<T: Send> ReadBuffer<T> {
    pub fn new(
        sender: Sender<Vec<T>>,
        slot_size: usize,
    ) -> Self {
        Self {
            sender,
            slot_size,
            buffer_size: 0,
            buffer: vec![],
        }
    }

    pub fn push(
        &mut self,
        data: T,
    ) -> Result<(), SendError<Vec<T>>> {
        self.buffer_size += std::mem::size_of_val(&data);
        self.buffer.push(data);

        if self.buffer_size >= self.slot_size {
            return self.flash();
        }

        Ok(())
    }

    pub fn flash(
        &mut self
    ) -> Result<(), SendError<Vec<T>>> {
        if self.buffer_size > 0 {
            self.buffer_size = 0;
            self.sender.send(std::mem::replace(
                &mut self.buffer,
                vec![],
            ))
        } else {
            Ok(())
        }
    }
}

impl<T: Send> Drop for ReadBuffer<T> {
    fn drop(&mut self) {
        if let Err(err) = self.flash() {
            report_error(
                String::from(
                    "Could not flash lines that were read",
                ),
                Some(err.to_string()),
            );
        }
    }
}
