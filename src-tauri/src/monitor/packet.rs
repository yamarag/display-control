use super::models::{Method, Target};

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

/// The command for the target, or `None` if its model is not switched over DDC.
pub fn packet_for(target: Target) -> Option<[u8; 7]> {
    let Method::Ddc { source, code, .. } = target.model.method else {
        return None;
    };
    let value = u8::try_from(target.input.value).ok()?;
    Some(switch_packet(source, code, value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::models::{Connector, MODELS, Model, ModelInput};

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

    #[test]
    fn builds_packets_only_for_ddc_models() {
        static INPUTS: &[ModelInput] = &[ModelInput {
            id: "usbC",
            name: "USB-C",
            connector: Connector::UsbC,
            value: 0xD1,
        }];
        static USB: Model = Model {
            id: "usb",
            name: "Usb",
            method: Method::EizoUsb { product_id: 1 },
            inputs: INPUTS,
        };
        let lg = Target::parse(MODELS, "45gx950a/usbC").unwrap();
        assert_eq!(
            packet_for(lg),
            Some([0x50, 0x84, 0x03, 0xF4, 0x00, 0xD1, 0x9C])
        );
        let usb = Target {
            model: &USB,
            input: &INPUTS[0],
        };
        assert_eq!(packet_for(usb), None);
    }
}
