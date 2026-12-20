//! Monitor model table, switch packets and EDID identification.

pub mod edid;
#[cfg(target_os = "macos")]
pub mod mac_framebuffer;
pub mod models;
pub mod packet;

use serde::Serialize;

pub use edid::identify;
pub use models::{Connector, MODELS, Method, Model, ModelInput, Target};
pub use packet::switch_packet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SwitchError {
    MonitorNotFound,
    SameModelTwice,
    SharedShortcut,
    SendFailed,
    Unsupported,
}

pub trait MonitorLink: Send + Sync {
    /// Models of the monitors connected now. The same model on two monitors appears twice.
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError>;
    fn switch(&self, target: Target) -> Result<(), SwitchError>;
}

/// Picks the way to reach the monitors on this computer.
pub fn platform_link() -> Box<dyn MonitorLink> {
    // The framebuffer I2C buses exist only on Intel Macs, but the code is built on every Mac.
    #[cfg(target_os = "macos")]
    if cfg!(target_arch = "x86_64") {
        return Box::new(mac_framebuffer::MacFramebufferLink);
    }
    Box::new(UnsupportedLink)
}

/// Used where switching is not supported yet.
struct UnsupportedLink;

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
}
