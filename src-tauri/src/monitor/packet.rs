/// I2C write address of the monitor.
const I2C_ADDRESS: u8 = 0x6E;

/// Builds `<source> 84 03 <code> 00 <value> <checksum>`.
pub fn switch_packet(source: u8, code: u8, value: u8) -> [u8; 7] {
    let body = [source, 0x84, 0x03, code, 0x00, value];
    let checksum = body.iter().fold(I2C_ADDRESS, |acc, b| acc ^ b);
    [
        body[0], body[1], body[2], body[3], body[4], body[5], checksum,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::models::{MODELS, Method, Target};

    #[test]
    fn builds_the_packets_that_worked_on_the_real_monitor() {
        let packet = |key| {
            let t = Target::parse(MODELS, key).unwrap();
            let Method::Ddc { source, code, .. } = t.model.method else {
                panic!()
            };
            switch_packet(source, code, u8::try_from(t.input.value).unwrap())
        };
        assert_eq!(
            packet("45gx950a/usbC"),
            [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD1, 0x9C]
        );
        assert_eq!(
            packet("45gx950a/displayPort"),
            [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD0, 0x9D]
        );
        assert_eq!(
            packet("45gx950a/hdmi1"),
            [0x50, 0x84, 0x03, 0xF4, 0x00, 0x90, 0xDD]
        );
        assert_eq!(
            packet("45gx950a/hdmi2"),
            [0x50, 0x84, 0x03, 0xF4, 0x00, 0x91, 0xDC]
        );
    }
}
