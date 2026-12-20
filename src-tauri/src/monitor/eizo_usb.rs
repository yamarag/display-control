//! Sends commands to EIZO monitors over USB HID, on Macs and Windows.

use std::ffi::{CStr, CString};

#[cfg(any(target_os = "macos", target_os = "windows"))]
use super::{MODELS, MonitorLink};
use super::{Method, Model, SwitchError, Target, only_one};

/// EIZO's USB vendor number.
pub const VENDOR_ID: u16 = 0x056D;
/// The report that carries the command.
pub const COMMAND_REPORT_ID: u8 = 2;
/// The report that carries the acknowledgement.
pub const ACK_REPORT_ID: u8 = 7;
pub const ACK_LENGTH: usize = 8;
/// How long the monitor needs before the acknowledgement can be read.
pub const ACK_DELAY: std::time::Duration = std::time::Duration::from_millis(50);

/// One HID device found. The same monitor can be listed several times, once per interface.
pub struct HidEntry {
    pub path: CString,
    pub product_id: u16,
}

/// The feature report that switches the monitor to the input with this value.
pub fn set_input_report(value: u16) -> [u8; 40] {
    let [low, high] = value.to_le_bytes();
    let mut report = [0; 40];
    report[..9].copy_from_slice(&[
        COMMAND_REPORT_ID,
        0x01,
        0xFF,
        0x48,
        0x00,
        0x00,
        0x00,
        low,
        high,
    ]);
    report
}

/// Whether the acknowledgement is report 7 followed by bytes 1 to 6 of what was sent.
pub fn accepted(ack: &[u8], sent: &[u8; 40]) -> bool {
    ack.len() >= 7 && ack[0] == ACK_REPORT_ID && ack[1..7] == sent[1..7]
}

/// What the acknowledgement says about the send. `None` means it could not be read, which counts
/// as sent: some models drop the USB connection while they switch.
pub fn outcome(ack: Option<&[u8]>, sent: &[u8; 40]) -> Result<(), SwitchError> {
    match ack {
        Some(ack) if !accepted(ack, sent) => Err(SwitchError::SendFailed),
        _ => Ok(()),
    }
}

/// The paths of the monitors with this product number, each counted once.
pub fn unique_paths(entries: &[HidEntry], product_id: u16) -> Vec<&CStr> {
    let mut paths: Vec<&CStr> = Vec::new();
    for entry in entries.iter().filter(|e| e.product_id == product_id) {
        if !paths.contains(&entry.path.as_c_str()) {
            paths.push(&entry.path);
        }
    }
    paths
}

/// One entry per monitor of each EIZO model in the table.
pub fn models_found(entries: &[HidEntry], models: &'static [Model]) -> Vec<&'static Model> {
    models
        .iter()
        .filter_map(|model| match model.method {
            Method::EizoUsb { product_id } => Some((model, product_id)),
            Method::Ddc { .. } => None,
        })
        .flat_map(|(model, product_id)| {
            std::iter::repeat_n(model, unique_paths(entries, product_id).len())
        })
        .collect()
}

/// The path of the one monitor with this product number.
pub fn only_path(entries: &[HidEntry], product_id: u16) -> Result<&CStr, SwitchError> {
    only_one(unique_paths(entries, product_id), |_| true)
}

/// The command for the target, or `None` if its model is not switched over USB.
pub fn report_for(target: Target) -> Option<(u16, [u8; 40])> {
    let Method::EizoUsb { product_id } = target.model.method else {
        return None;
    };
    Some((product_id, set_input_report(target.input.value)))
}

/// Looks for the monitors again on every call, so plugging and unplugging needs no restart.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub struct EizoUsbLink;

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl EizoUsbLink {
    fn entries(api: &hidapi::HidApi) -> Vec<HidEntry> {
        api.device_list()
            .filter(|info| info.vendor_id() == VENDOR_ID)
            .map(|info| HidEntry {
                path: info.path().to_owned(),
                product_id: info.product_id(),
            })
            .collect()
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl MonitorLink for EizoUsbLink {
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
        let api = hidapi::HidApi::new().map_err(|_| SwitchError::SendFailed)?;
        Ok(models_found(&Self::entries(&api), MODELS))
    }

    fn switch(&self, target: Target) -> Result<(), SwitchError> {
        let (product_id, report) = report_for(target).ok_or(SwitchError::Unsupported)?;
        let api = hidapi::HidApi::new().map_err(|_| SwitchError::SendFailed)?;
        let entries = Self::entries(&api);
        let path = only_path(&entries, product_id)?;
        let device = api.open_path(path).map_err(|_| SwitchError::SendFailed)?;
        device
            .send_feature_report(&report)
            .map_err(|_| SwitchError::SendFailed)?;
        std::thread::sleep(ACK_DELAY);
        let mut ack = [0; ACK_LENGTH];
        ack[0] = ACK_REPORT_ID;
        let ack = device
            .get_feature_report(&mut ack)
            .ok()
            .map(|length| &ack[..length.min(ACK_LENGTH)]);
        outcome(ack, &report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::{Connector, Method, ModelInput};

    fn entry(path: &str, product_id: u16) -> HidEntry {
        HidEntry {
            path: CString::new(path).unwrap(),
            product_id,
        }
    }

    #[test]
    fn builds_the_input_report() {
        let report = set_input_report(0x0301);
        assert_eq!(
            report[..9],
            [0x02, 0x01, 0xFF, 0x48, 0x00, 0x00, 0x00, 0x01, 0x03]
        );
        assert!(report[9..].iter().all(|b| *b == 0));
    }

    #[test]
    fn builds_reports_only_for_usb_models() {
        static INPUTS: &[ModelInput] = &[ModelInput {
            id: "usbC",
            name: "USB-C",
            connector: Connector::UsbC,
            value: 0x0301,
        }];
        static USB: Model = Model {
            id: "usb",
            name: "Usb",
            method: Method::EizoUsb { product_id: 7 },
            inputs: INPUTS,
        };
        let usb = Target {
            model: &USB,
            input: &INPUTS[0],
        };
        assert_eq!(report_for(usb), Some((7, set_input_report(0x0301))));
        let lg = Target::parse(crate::monitor::MODELS, "45gx950a/usbC").unwrap();
        assert_eq!(report_for(lg), None);
    }

    #[test]
    fn checks_the_acknowledgement() {
        let sent = set_input_report(0x0301);
        let mut ack = vec![0x07];
        ack.extend_from_slice(&sent[1..7]);
        assert!(accepted(&ack, &sent));
        ack.push(0xAA);
        assert!(accepted(&ack, &sent), "bytes after the sixth do not matter");
        let mut wrong_first = ack.clone();
        wrong_first[0] = 0x08;
        assert!(!accepted(&wrong_first, &sent));
        let mut wrong_middle = ack.clone();
        wrong_middle[3] ^= 0xFF;
        assert!(!accepted(&wrong_middle, &sent));
        assert!(!accepted(&ack[..6], &sent));
        assert!(!accepted(&[], &sent));
    }

    #[test]
    fn unreadable_acknowledgement_counts_as_sent_and_wrong_one_as_failed() {
        let sent = set_input_report(0x0301);
        let mut good = vec![0x07];
        good.extend_from_slice(&sent[1..7]);
        assert_eq!(outcome(Some(&good), &sent), Ok(()));
        assert_eq!(outcome(None, &sent), Ok(()));
        assert_eq!(
            outcome(Some(&[0x07, 0, 0, 0, 0, 0, 0]), &sent),
            Err(SwitchError::SendFailed)
        );
    }

    #[test]
    fn counts_each_monitor_once_however_many_interfaces_it_lists() {
        let entries = [
            entry("a1", 0x4036),
            entry("a1", 0x4036),
            entry("a2", 0x4036),
            entry("b1", 0x1234),
        ];
        let paths = unique_paths(&entries, 0x4036);
        assert_eq!(paths, [c"a1", c"a2"]);
        assert!(unique_paths(&entries, 0x9999).is_empty());
    }

    #[test]
    fn opens_only_when_exactly_one_monitor_matches() {
        assert_eq!(
            only_path(&[], 0x4036).err(),
            Some(SwitchError::MonitorNotFound)
        );
        let other = [entry("b1", 0x1234)];
        assert_eq!(
            only_path(&other, 0x4036).err(),
            Some(SwitchError::MonitorNotFound)
        );
        let one = [
            entry("a1", 0x4036),
            entry("a1", 0x4036),
            entry("b1", 0x1234),
        ];
        assert_eq!(only_path(&one, 0x4036), Ok(c"a1"));
        let two = [entry("a1", 0x4036), entry("a2", 0x4036)];
        assert_eq!(
            only_path(&two, 0x4036).err(),
            Some(SwitchError::SameModelTwice)
        );
    }

    #[test]
    fn lists_the_eizo_models_that_are_plugged_in() {
        static INPUTS: &[ModelInput] = &[ModelInput {
            id: "usbC",
            name: "USB-C",
            connector: Connector::UsbC,
            value: 0x0301,
        }];
        static MODELS: &[Model] = &[
            Model {
                id: "eizo",
                name: "Eizo",
                method: Method::EizoUsb { product_id: 0x4036 },
                inputs: INPUTS,
            },
            Model {
                id: "ddc",
                name: "Ddc",
                method: Method::Ddc {
                    manufacturer: [0, 0],
                    product_codes: &[1],
                    source: 0,
                    code: 0,
                },
                inputs: INPUTS,
            },
        ];
        let entries = [
            entry("a1", 0x4036),
            entry("a1", 0x4036),
            entry("a2", 0x4036),
        ];
        let found: Vec<_> = models_found(&entries, MODELS)
            .iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(found, ["eizo", "eizo"]);
        assert!(models_found(&[], MODELS).is_empty());
    }
}
