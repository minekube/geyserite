//! Plugin message (custom payload) utilities
//!
//! Ported from: org/geysermc/geyser/util/PluginMessageUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/PluginMessageUtils.java

use crate::session::GeyserSession;
use once_cell::sync::Lazy;

/// Geyser brand name
const GEYSER_NAME: &str = "Geyser";

// Placeholder for when ServerboundCustomPayloadPacket is ported
struct ServerboundCustomPayloadPacket {
    channel: String,
    data: Vec<u8>,
}

impl ServerboundCustomPayloadPacket {
    fn new(channel: String, data: Vec<u8>) -> Self {
        Self { channel, data }
    }
}

/// Prebuilt Geyser brand data as VarInt length + UTF-8 bytes
static GEYSER_BRAND_DATA: Lazy<Vec<u8>> = Lazy::new(|| {
    let brand_bytes = GEYSER_NAME.as_bytes();
    let var_int_length = write_var_int(brand_bytes.len() as i32);

    let mut data = Vec::with_capacity(var_int_length.len() + brand_bytes.len());
    data.extend_from_slice(&var_int_length);
    data.extend_from_slice(brand_bytes);
    data
});

/// Get the prebuilt brand as a byte slice
///
/// Returns the brand information of the Geyser client
pub fn get_geyser_brand_data() -> &'static [u8] {
    &GEYSER_BRAND_DATA
}

/// Send a custom payload message to the Java server
pub fn send_message(_session: &mut GeyserSession, channel: &str, data: Vec<u8>) {
    let _packet = ServerboundCustomPayloadPacket::new(channel.to_string(), data);
    // TODO: session.send_downstream_packet(packet);
}

/// Encode an integer as a VarInt
fn write_var_int(mut value: i32) -> Vec<u8> {
    let mut data = Vec::with_capacity(get_var_int_length(value));

    loop {
        let mut temp = (value & 0b01111111) as u8;
        value = (value as u32 >> 7) as i32;

        if value != 0 {
            temp |= 0b10000000;
        }

        data.push(temp);

        if value == 0 {
            break;
        }
    }

    data
}

/// Get the length in bytes of a VarInt encoding
fn get_var_int_length(number: i32) -> usize {
    if (number & 0xFFFFFF80u32 as i32) == 0 {
        1
    } else if (number & 0xFFFFC000u32 as i32) == 0 {
        2
    } else if (number & 0xFFE00000u32 as i32) == 0 {
        3
    } else if (number & 0xF0000000u32 as i32) == 0 {
        4
    } else {
        5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_var_int_length() {
        assert_eq!(get_var_int_length(0), 1);
        assert_eq!(get_var_int_length(127), 1);
        assert_eq!(get_var_int_length(128), 2);
        assert_eq!(get_var_int_length(16383), 2);
        assert_eq!(get_var_int_length(16384), 3);
        assert_eq!(get_var_int_length(2097151), 3);
        assert_eq!(get_var_int_length(2097152), 4);
        assert_eq!(get_var_int_length(268435455), 4);
        assert_eq!(get_var_int_length(268435456), 5);
    }

    #[test]
    fn test_write_var_int() {
        assert_eq!(write_var_int(0), vec![0]);
        assert_eq!(write_var_int(1), vec![1]);
        assert_eq!(write_var_int(127), vec![127]);
        assert_eq!(write_var_int(128), vec![128, 1]);
        assert_eq!(write_var_int(255), vec![255, 1]);
        assert_eq!(write_var_int(25565), vec![221, 199, 1]);
    }

    #[test]
    fn test_geyser_brand_data() {
        let brand_data = get_geyser_brand_data();

        // Should start with VarInt length
        assert!(!brand_data.is_empty());

        // The brand name "Geyser" is 6 bytes, so first byte should be 6
        assert_eq!(brand_data[0], 6);

        // Followed by "Geyser" in UTF-8
        assert_eq!(&brand_data[1..7], b"Geyser");
    }
}
