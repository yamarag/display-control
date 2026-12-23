use super::models::{Method, Model};

/// Finds the model for an EDID by manufacturer and product code.
pub fn identify(models: &'static [Model], edid: &[u8]) -> Option<&'static Model> {
    const HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
    let block = edid.get(..128)?;
    if block[..8] != HEADER || block.iter().fold(0u8, |a, b| a.wrapping_add(*b)) != 0 {
        return None;
    }
    let manufacturer = [block[8], block[9]];
    let product = u16::from_le_bytes([block[10], block[11]]);
    find_model(models, manufacturer, product)
}

/// Finds the model switched over DDC by the two manufacturer bytes and the product code of an EDID.
pub fn find_model(
    models: &'static [Model],
    manufacturer: [u8; 2],
    product: u16,
) -> Option<&'static Model> {
    models.iter().find(|m| match &m.method {
        Method::Ddc {
            manufacturer: mfg,
            product_codes,
            ..
        } => *mfg == manufacturer && product_codes.contains(&product),
        Method::EizoUsb { .. } => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::models::{Connector, ModelInput};

    static INPUTS: &[ModelInput] = &[ModelInput {
        id: "usbC",
        name: "USB-C",
        connector: Connector::UsbC,
        value: 1,
    }];

    static TEST_MODELS: &[Model] = &[
        Model {
            id: "first",
            name: "First",
            method: Method::Ddc {
                manufacturer: [0x1E, 0x6D],
                product_codes: &[0x9E9F, 0x9E9E],
                source: 0x50,
                code: 0xF4,
            },
            inputs: INPUTS,
        },
        Model {
            id: "second",
            name: "Second",
            method: Method::Ddc {
                manufacturer: [0x1E, 0x6D],
                product_codes: &[0x1234],
                source: 0x50,
                code: 0xF4,
            },
            inputs: INPUTS,
        },
        Model {
            id: "usb",
            name: "Usb",
            method: Method::EizoUsb { product_id: 0x4036 },
            inputs: INPUTS,
        },
    ];

    /// Header, manufacturer, product code (bytes 10 and 11, low byte first) and a checksum byte.
    fn sample_edid(mfg: [u8; 2], product: u16) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        e[8..10].copy_from_slice(&mfg);
        e[10..12].copy_from_slice(&product.to_le_bytes());
        let sum: u8 = e[..127].iter().fold(0u8, |a, b| a.wrapping_add(*b));
        e[127] = 0u8.wrapping_sub(sum);
        e
    }

    fn id_of(mfg: [u8; 2], product: u16) -> Option<&'static str> {
        identify(TEST_MODELS, &sample_edid(mfg, product)).map(|m| m.id)
    }

    #[test]
    fn the_45gx950a_is_found_on_every_port_it_was_read_on() {
        // The number depends on the port: USB-C, then DisplayPort.
        for product in [0x9E9F, 0x9E9D] {
            let model = identify(crate::monitor::MODELS, &sample_edid([0x1E, 0x6D], product));
            assert_eq!(model.map(|m| m.id), Some("45gx950a"), "{product:04X}");
        }
    }

    #[test]
    fn identifies_models_by_product_code() {
        assert_eq!(id_of([0x1E, 0x6D], 0x9E9F), Some("first"));
        assert_eq!(id_of([0x1E, 0x6D], 0x9E9E), Some("first"));
        assert_eq!(id_of([0x1E, 0x6D], 0x1234), Some("second"));
        assert_eq!(id_of([0x1E, 0x6D], 0x0001), None);
        assert_eq!(id_of([0x06, 0x10], 0x9E9F), None);
    }

    #[test]
    fn rejects_broken_edid() {
        let mut bad_sum = sample_edid([0x1E, 0x6D], 0x9E9F);
        bad_sum[127] = bad_sum[127].wrapping_add(1);
        assert!(identify(TEST_MODELS, &bad_sum).is_none());
        assert!(identify(TEST_MODELS, &[]).is_none());
        assert!(identify(TEST_MODELS, &[0u8; 128]).is_none());
        let short = sample_edid([0x1E, 0x6D], 0x9E9F);
        assert!(identify(TEST_MODELS, &short[..127]).is_none());
    }
}
