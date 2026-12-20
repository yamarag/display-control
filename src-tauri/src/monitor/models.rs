use serde::Serialize;

pub enum Method {
    Ddc {
        manufacturer: [u8; 2],
        product_codes: &'static [u16],
        source: u8,
        code: u8,
    },
    EizoUsb {
        product_id: u16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connector {
    UsbC,
    DisplayPort,
    Hdmi,
}

pub struct ModelInput {
    pub id: &'static str,
    pub name: &'static str,
    pub connector: Connector,
    pub value: u16,
}

pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub method: Method,
    pub inputs: &'static [ModelInput],
}

impl Model {
    /// "Control+Alt+Digit1" for index 0 up to "Control+Alt+Digit9" for index 8.
    pub fn default_shortcut(index: usize) -> Option<String> {
        (index < 9).then(|| format!("Control+Alt+Digit{}", index + 1))
    }
}

/// Only models checked on real hardware. Do not add the others before they are checked
/// (45GX950B-B: #4, EV2785: #5, 43UD79T-B: #6).
pub static MODELS: &[Model] = &[Model {
    id: "45gx950a",
    name: "LG UltraGear 45GX950A-B",
    method: Method::Ddc {
        manufacturer: [0x1E, 0x6D],
        product_codes: &[0x9E9F],
        source: 0x50,
        code: 0xF4,
    },
    inputs: &[
        ModelInput {
            id: "usbC",
            name: "USB-C",
            connector: Connector::UsbC,
            value: 0xD1,
        },
        ModelInput {
            id: "displayPort",
            name: "DisplayPort",
            connector: Connector::DisplayPort,
            value: 0xD0,
        },
        ModelInput {
            id: "hdmi1",
            name: "HDMI 1",
            connector: Connector::Hdmi,
            value: 0x90,
        },
        ModelInput {
            id: "hdmi2",
            name: "HDMI 2",
            connector: Connector::Hdmi,
            value: 0x91,
        },
    ],
}];

#[derive(Clone, Copy)]
pub struct Target {
    pub model: &'static Model,
    pub input: &'static ModelInput,
}

impl Target {
    /// Parses a key such as "45gx950a/usbC".
    pub fn parse(models: &'static [Model], key: &str) -> Option<Target> {
        let (model_id, input_id) = key.split_once('/')?;
        let model = models.iter().find(|m| m.id == model_id)?;
        let input = model.inputs.iter().find(|i| i.id == input_id)?;
        Some(Target { model, input })
    }

    pub fn key(&self) -> String {
        format!("{}/{}", self.model.id, self.input.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_has_no_clashes() {
        let mut ids = HashSet::new();
        let mut ddc = HashSet::new();
        let mut usb = HashSet::new();
        let mut keys = HashSet::new();
        for model in MODELS {
            assert!(ids.insert(model.id), "duplicate model id {}", model.id);
            match &model.method {
                Method::Ddc {
                    manufacturer,
                    product_codes,
                    ..
                } => {
                    for code in *product_codes {
                        assert!(ddc.insert((*manufacturer, *code)), "duplicate EDID pair");
                    }
                    for input in model.inputs {
                        assert!(input.value <= 0xFF, "{} does not fit in a byte", input.id);
                    }
                }
                Method::EizoUsb { product_id } => {
                    assert!(usb.insert(*product_id), "duplicate USB id");
                }
            }
            for input in model.inputs {
                let target = Target { model, input };
                assert!(keys.insert(target.key()), "duplicate key {}", target.key());
            }
        }
    }

    #[test]
    fn unknown_targets_are_rejected() {
        assert!(Target::parse(MODELS, "45gx950a/vga").is_none());
        assert!(Target::parse(MODELS, "nope/usbC").is_none());
        assert!(Target::parse(MODELS, "").is_none());
    }

    #[test]
    fn keys_round_trip() {
        let t = Target::parse(MODELS, "45gx950a/hdmi2").unwrap();
        assert_eq!(t.key(), "45gx950a/hdmi2");
    }

    #[test]
    fn default_shortcuts_follow_the_index() {
        assert_eq!(
            Model::default_shortcut(0).as_deref(),
            Some("Control+Alt+Digit1")
        );
        assert_eq!(
            Model::default_shortcut(8).as_deref(),
            Some("Control+Alt+Digit9")
        );
        assert_eq!(Model::default_shortcut(9), None);
    }
}
