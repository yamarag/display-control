//! Monitor model table, switch packets and EDID identification.

pub mod edid;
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
