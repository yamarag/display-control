//! Finds the connected monitors from the display configuration Windows keeps, without asking the
//! graphics driver directly. A monitor that Windows is not set to use is not found.

use super::Model;
#[cfg(target_os = "windows")]
use super::SwitchError;
use super::edid::find_model;

/// `edidManufactureId` holds the two manufacturer bytes of the EDID in memory order.
pub fn model_of(
    models: &'static [Model],
    manufacture_id: u16,
    product_code: u16,
) -> Option<&'static Model> {
    find_model(models, manufacture_id.to_le_bytes(), product_code)
}

/// The models of the monitors in use now. The same model on two monitors appears twice.
#[cfg(target_os = "windows")]
pub fn connected_models() -> Result<Vec<&'static Model>, SwitchError> {
    let paths = active_paths()?;
    let models = paths.iter().filter_map(|path| {
        let (manufacture_id, product_code) = edid_ids(path)?;
        model_of(super::MODELS, manufacture_id, product_code)
    });
    Ok(models.collect())
}

#[cfg(target_os = "windows")]
use windows_sys::Win32::{
    Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo,
        GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    },
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
};

/// One path for each monitor in use.
#[cfg(target_os = "windows")]
fn active_paths() -> Result<Vec<DISPLAYCONFIG_PATH_INFO>, SwitchError> {
    // The displays can change between the two calls. Then the sizes have to be asked again.
    const TRIES: usize = 5;
    for _ in 0..TRIES {
        let (mut path_count, mut mode_count) = (0, 0);
        // SAFETY: both counts are valid for writing.
        let status = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        // SAFETY: the counts are the lengths of the two buffers, and the topology is not asked for.
        let status = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                std::ptr::null_mut(),
            )
        };
        match status {
            ERROR_SUCCESS => {
                paths.truncate(path_count as usize);
                return Ok(paths);
            }
            ERROR_INSUFFICIENT_BUFFER => {}
            _ => break,
        }
    }
    Err(SwitchError::MonitorNotFound)
}

/// The manufacturer and the product code from the EDID of the monitor on the path.
#[cfg(target_os = "windows")]
fn edid_ids(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(u16, u16)> {
    /// `edidIdsValid` in `DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS`.
    const EDID_IDS_VALID: u32 = 1 << 2;
    let mut name = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    name.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    name.header.adapterId = path.targetInfo.adapterId;
    name.header.id = path.targetInfo.id;
    // SAFETY: the header starts a buffer of the type and the size it states.
    let status = unsafe { DisplayConfigGetDeviceInfo((&raw mut name).cast()) };
    // SAFETY: every bit pattern of the flags is a valid number.
    let flags = unsafe { name.flags.Anonymous.value };
    (status == ERROR_SUCCESS as i32 && flags & EDID_IDS_VALID != 0)
        .then_some((name.edidManufactureId, name.edidProductCodeId))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::MODELS;

    #[test]
    fn finds_models_by_the_ids_windows_reports() {
        let id = |manufacture_id, product| model_of(MODELS, manufacture_id, product).map(|m| m.id);
        assert_eq!(id(0x6D1E, 0x9E9F), Some("45gx950a"));
        assert_eq!(id(0x1E6D, 0x9E9F), None);
        assert_eq!(id(0x6D1E, 0x1234), None);
        assert_eq!(id(0, 0), None);
    }

    /// Only reads, so it is safe on any PC, with or without a monitor.
    #[cfg(target_os = "windows")]
    #[test]
    fn looking_for_monitors_works_on_this_pc() {
        assert!(connected_models().is_ok());
    }
}
