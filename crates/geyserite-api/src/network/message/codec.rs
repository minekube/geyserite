//! Reads and writes the values of a message
//!
//! Ported from: org/geysermc/geyser/api/network/message/MessageCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/message/MessageCodec.java

use uuid::Uuid;

use super::MessageBuffer;
use crate::network::BoxError;

/// How values look in the bytes of a message. Extensions can bring their own, and
/// [`super::ByteBufCodec`] is the one Minecraft uses.
pub trait MessageCodec<B: MessageBuffer>: Send + Sync + 'static {
    fn read_boolean(&self, buffer: &mut B) -> Result<bool, BoxError>;
    fn read_byte(&self, buffer: &mut B) -> Result<i8, BoxError>;
    fn read_short(&self, buffer: &mut B) -> Result<i16, BoxError>;
    fn read_int(&self, buffer: &mut B) -> Result<i32, BoxError>;
    fn read_float(&self, buffer: &mut B) -> Result<f32, BoxError>;
    fn read_double(&self, buffer: &mut B) -> Result<f64, BoxError>;
    fn read_long(&self, buffer: &mut B) -> Result<i64, BoxError>;
    fn read_var_int(&self, buffer: &mut B) -> Result<i32, BoxError>;
    fn read_unsigned_var_int(&self, buffer: &mut B) -> Result<u32, BoxError>;
    fn read_var_long(&self, buffer: &mut B) -> Result<i64, BoxError>;
    fn read_unsigned_var_long(&self, buffer: &mut B) -> Result<u64, BoxError>;
    fn read_string(&self, buffer: &mut B) -> Result<String, BoxError>;

    /// Fails if the string has more than `max_length` UTF-16 characters, which is how Java counts
    fn read_string_max(&self, buffer: &mut B, max_length: usize) -> Result<String, BoxError>;

    fn read_uuid(&self, buffer: &mut B) -> Result<Uuid, BoxError>;

    fn write_boolean(&self, buffer: &mut B, value: bool);
    fn write_byte(&self, buffer: &mut B, value: i8);
    fn write_short(&self, buffer: &mut B, value: i16);
    fn write_int(&self, buffer: &mut B, value: i32);
    fn write_float(&self, buffer: &mut B, value: f32);
    fn write_double(&self, buffer: &mut B, value: f64);
    fn write_long(&self, buffer: &mut B, value: i64);
    fn write_var_int(&self, buffer: &mut B, value: i32);
    fn write_unsigned_var_int(&self, buffer: &mut B, value: u32);
    fn write_var_long(&self, buffer: &mut B, value: i64);
    fn write_unsigned_var_long(&self, buffer: &mut B, value: u64);
    fn write_string(&self, buffer: &mut B, value: &str);
    fn write_uuid(&self, buffer: &mut B, value: Uuid);

    /// An empty buffer to write a message to
    fn create_buffer(&self) -> B;

    /// A buffer to read a message from
    fn create_buffer_of(&self, data: &[u8]) -> B;
}
