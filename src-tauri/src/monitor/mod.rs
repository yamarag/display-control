//! Monitor model table, switch packets, EDID identification, and the links that reach the monitors
//! on this computer (`platform_link` picks them).

pub mod edid;
pub mod eizo_usb;
#[cfg(target_os = "macos")]
pub mod mac_framebuffer;
pub mod models;
pub mod nvapi;
pub mod packet;
pub mod windows_displays;

use serde::Serialize;

pub use edid::identify;
pub use models::{Connector, MODELS, Method, Model, ModelInput, MonitorInfo, Target};
pub use packet::{packet_for, switch_packet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SwitchError {
    MonitorNotFound,
    SameModelTwice,
    SharedShortcut,
    SendFailed,
    /// Windows sees the monitor, but it is not on an NVIDIA graphics card.
    NotOnNvidia,
    Unsupported,
}

pub trait MonitorLink: Send + Sync {
    /// Models of the monitors connected now. The same model on two monitors appears twice.
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError>;
    fn switch(&self, target: Target) -> Result<(), SwitchError>;
}

/// Picks the ways to reach the monitors on this computer: DDC through the graphics hardware for
/// the models that use it, and USB for the models that use it.
pub fn platform_link() -> Box<dyn MonitorLink> {
    Box::new(CombinedLink {
        ddc: ddc_link(),
        usb: usb_link(),
    })
}

fn ddc_link() -> Box<dyn MonitorLink> {
    // The framebuffer I2C buses exist only on Intel Macs, but the code is built on every Mac.
    #[cfg(target_os = "macos")]
    if cfg!(target_arch = "x86_64") {
        return Box::new(mac_framebuffer::MacFramebufferLink);
    }
    #[cfg(target_os = "windows")]
    return Box::new(nvapi::NvapiLink::default());
    #[cfg(not(target_os = "windows"))]
    Box::new(UnsupportedLink)
}

fn usb_link() -> Box<dyn MonitorLink> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    return Box::new(eizo_usb::EizoUsbLink);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Box::new(UnsupportedLink)
}

/// Uses `ddc` for the models switched over DDC and `usb` for the models switched over USB.
pub struct CombinedLink {
    pub ddc: Box<dyn MonitorLink>,
    pub usb: Box<dyn MonitorLink>,
}

impl MonitorLink for CombinedLink {
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
        let results = [self.ddc.connected(), self.usb.connected()];
        let found: Vec<_> = results.iter().flatten().flatten().copied().collect();
        if !found.is_empty() {
            return Ok(found);
        }
        // Nothing found: report why, unless every link looked and saw nothing.
        match results.into_iter().find_map(Result::err) {
            Some(error) => Err(error),
            None => Ok(found),
        }
    }

    fn switch(&self, target: Target) -> Result<(), SwitchError> {
        match target.model.method {
            Method::Ddc { .. } => self.ddc.switch(target),
            Method::EizoUsb { .. } => self.usb.switch(target),
        }
    }
}

/// The one item that matches, or `MonitorNotFound` for none and `SameModelTwice` for several.
pub(crate) fn only_one<T>(items: Vec<T>, is_target: impl Fn(&T) -> bool) -> Result<T, SwitchError> {
    let mut matches = items.into_iter().filter(is_target);
    let first = matches.next().ok_or(SwitchError::MonitorNotFound)?;
    match matches.next() {
        None => Ok(first),
        Some(_) => Err(SwitchError::SameModelTwice),
    }
}

/// Used where switching is not supported yet.
#[cfg(any(test, not(target_os = "windows")))]
struct UnsupportedLink;

#[cfg(any(test, not(target_os = "windows")))]
impl MonitorLink for UnsupportedLink {
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
        Err(SwitchError::Unsupported)
    }

    fn switch(&self, _target: Target) -> Result<(), SwitchError> {
        Err(SwitchError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn unsupported_link_refuses_everything() {
        let target = Target::parse(MODELS, "45gx950a/usbC").unwrap();
        assert_eq!(
            UnsupportedLink.connected().err(),
            Some(SwitchError::Unsupported)
        );
        assert_eq!(
            UnsupportedLink.switch(target),
            Err(SwitchError::Unsupported)
        );
    }

    #[test]
    fn sends_only_when_the_model_is_connected_once() {
        let only = |ids: &[&'static str]| {
            let monitors = ids.iter().enumerate().map(|(i, id)| (i, *id)).collect();
            only_one(monitors, |(_, id)| *id == "a").map(|(i, _)| i)
        };
        assert_eq!(only(&[]), Err(SwitchError::MonitorNotFound));
        assert_eq!(only(&["b"]), Err(SwitchError::MonitorNotFound));
        assert_eq!(only(&["b", "a"]), Ok(1));
        assert_eq!(only(&["a", "b", "a"]), Err(SwitchError::SameModelTwice));
    }

    static INPUTS: &[ModelInput] = &[ModelInput {
        id: "in",
        name: "In",
        connector: Connector::UsbC,
        value: 1,
    }];
    static DDC_MODEL: Model = Model {
        id: "ddc",
        name: "Ddc",
        method: Method::Ddc {
            manufacturer: [0, 0],
            product_codes: &[1],
            source: 0,
            code: 0,
        },
        inputs: INPUTS,
    };
    static USB_MODEL: Model = Model {
        id: "usb",
        name: "Usb",
        method: Method::EizoUsb { product_id: 1 },
        inputs: INPUTS,
    };

    /// Remembers the ids it was asked to switch to and answers with fixed results.
    struct FakeLink {
        found: Result<Vec<&'static Model>, SwitchError>,
        switched: Mutex<Vec<&'static str>>,
    }

    impl FakeLink {
        fn new(found: Result<Vec<&'static Model>, SwitchError>) -> Arc<Self> {
            Arc::new(Self {
                found,
                switched: Mutex::new(Vec::new()),
            })
        }
    }

    impl MonitorLink for Arc<FakeLink> {
        fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
            self.found.clone()
        }

        fn switch(&self, target: Target) -> Result<(), SwitchError> {
            self.switched.lock().unwrap().push(target.model.id);
            Ok(())
        }
    }

    fn combined(ddc: &Arc<FakeLink>, usb: &Arc<FakeLink>) -> CombinedLink {
        CombinedLink {
            ddc: Box::new(Arc::clone(ddc)),
            usb: Box::new(Arc::clone(usb)),
        }
    }

    fn target(model: &'static Model) -> Target {
        Target {
            model,
            input: &INPUTS[0],
        }
    }

    #[test]
    fn combined_link_uses_the_link_for_the_model() {
        let ddc = FakeLink::new(Ok(vec![]));
        let usb = FakeLink::new(Ok(vec![]));
        let link = combined(&ddc, &usb);
        assert_eq!(link.switch(target(&DDC_MODEL)), Ok(()));
        assert_eq!(link.switch(target(&USB_MODEL)), Ok(()));
        assert_eq!(*ddc.switched.lock().unwrap(), ["ddc"]);
        assert_eq!(*usb.switched.lock().unwrap(), ["usb"]);
    }

    #[test]
    fn one_failing_link_does_not_hide_the_other() {
        let ids = |link: &CombinedLink| {
            link.connected()
                .map(|found| found.iter().map(|m| m.id).collect::<Vec<_>>())
        };
        let failing = || FakeLink::new(Err(SwitchError::Unsupported));
        let finds = |models: Vec<&'static Model>| FakeLink::new(Ok(models));
        assert_eq!(
            ids(&combined(&failing(), &finds(vec![&USB_MODEL]))),
            Ok(vec!["usb"])
        );
        assert_eq!(
            ids(&combined(
                &finds(vec![&DDC_MODEL]),
                &finds(vec![&USB_MODEL])
            )),
            Ok(vec!["ddc", "usb"])
        );
        assert_eq!(ids(&combined(&finds(vec![]), &finds(vec![]))), Ok(vec![]));
        assert_eq!(
            ids(&combined(&failing(), &finds(vec![]))),
            Err(SwitchError::Unsupported)
        );
        assert_eq!(
            ids(&combined(&failing(), &failing())),
            Err(SwitchError::Unsupported)
        );
    }
}
