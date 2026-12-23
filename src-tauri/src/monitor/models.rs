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
    name: "45GX950A-B",
    method: Method::Ddc {
        manufacturer: [0x1E, 0x6D],
        // USB-C, DisplayPort. HDMI has not been read yet.
        product_codes: &[0x9E9F, 0x9E9D],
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

/// A connected model as the windows get it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MonitorInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub inputs: Vec<InputInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InputInfo {
    /// `Target::key()`.
    pub target: String,
    pub name: &'static str,
    pub connector: Connector,
}

impl MonitorInfo {
    /// One entry per model, even when the same model is connected twice.
    pub fn list(connected: &[&'static Model]) -> Vec<MonitorInfo> {
        let mut list: Vec<MonitorInfo> = Vec::new();
        for model in connected {
            if list.iter().any(|info| info.id == model.id) {
                continue;
            }
            let inputs = model.inputs.iter().map(|input| InputInfo {
                target: Target { model, input }.key(),
                name: input.name,
                connector: input.connector,
            });
            list.push(MonitorInfo {
                id: model.id,
                name: model.name,
                inputs: inputs.collect(),
            });
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_same_model_twice_is_listed_once() {
        let model = &MODELS[0];
        let list = MonitorInfo::list(&[model, model]);
        assert_eq!(list.len(), 1);
        assert!(MonitorInfo::list(&[]).is_empty());
    }

    #[test]
    fn monitor_info_has_the_shape_the_windows_expect() {
        let list = serde_json::to_value(MonitorInfo::list(&[&MODELS[0]])).unwrap();
        assert_eq!(list[0]["id"], "45gx950a");
        assert_eq!(list[0]["name"], "45GX950A-B");
        assert_eq!(
            list[0]["inputs"][1],
            serde_json::json!({
                "target": "45gx950a/displayPort",
                "name": "DisplayPort",
                "connector": "displayPort",
            })
        );
    }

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
