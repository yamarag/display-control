//! Sends commands through NVAPI, which comes with the NVIDIA driver on Windows.
//!
//! NVAPI is used for nothing but sending a command to a monitor in the table. Monitors are found
//! without it (see `windows_displays`), so that opening the panel never asks the graphics driver.

use super::{MODELS, Model, SwitchError, Target, identify, only_one, packet_for};
#[cfg(target_os = "windows")]
use super::{MonitorLink, windows_displays};

pub const MONITOR_WRITE_ADDRESS: u8 = 0x6E;

/// `NV_EDID_V3` from nvapi.h.
#[repr(C)]
pub struct NvEdidV3 {
    version: u32,
    data: [u8; 256],
    size: u32,
    edid_id: u32,
    offset: u32,
}

/// `NV_I2C_INFO_V3` from nvapi.h.
#[repr(C)]
pub struct NvI2cInfoV3 {
    version: u32,
    display_mask: u32,
    is_ddc_port: u8,
    device_address: u8,
    register_address: *mut u8,
    register_address_size: u32,
    data: *mut u8,
    data_size: u32,
    speed: u32,
    speed_khz: u32,
    port_id: u8,
    is_port_id_set: u32,
}

/// `MAKE_NVAPI_VERSION` from nvapi.h.
const fn struct_version<T>(version: u32) -> u32 {
    size_of::<T>() as u32 | version << 16
}

/// The NVIDIA GPUs of this PC.
pub trait Gpus {
    type Gpu: Copy;
    /// `None` if the driver does not answer, here and below.
    fn all(&self) -> Option<Vec<Self::Gpu>>;
    /// One bit for each output with a monitor.
    fn connected_outputs(&self, gpu: Self::Gpu) -> Option<u32>;
    fn edid(&self, gpu: Self::Gpu, output: u32) -> Option<Vec<u8>>;
    fn write(&self, gpu: Self::Gpu, output: u32, packet: [u8; 7]) -> bool;
}

pub fn edid_request() -> NvEdidV3 {
    NvEdidV3 {
        version: struct_version::<NvEdidV3>(3),
        data: [0; 256],
        size: 0,
        edid_id: 0,
        offset: 0,
    }
}

/// The first byte of the packet goes out as the register address, right before the others. The
/// packet must outlive the request.
pub fn write_request(output: u32, packet: &mut [u8; 7]) -> NvI2cInfoV3 {
    /// `NVAPI_I2C_SPEED_DEPRECATED`
    const SPEED_DEPRECATED: u32 = 0xFFFF;
    /// `NVAPI_I2C_SPEED_DEFAULT`
    const SPEED_DEFAULT: u32 = 0;
    let (source, rest) = packet.split_at_mut(1);
    NvI2cInfoV3 {
        version: struct_version::<NvI2cInfoV3>(3),
        display_mask: output,
        is_ddc_port: 1,
        device_address: MONITOR_WRITE_ADDRESS,
        register_address: source.as_mut_ptr(),
        register_address_size: source.len() as u32,
        data: rest.as_mut_ptr(),
        data_size: rest.len() as u32,
        speed: SPEED_DEPRECATED,
        speed_khz: SPEED_DEFAULT,
        port_id: 0,
        is_port_id_set: 0,
    }
}

/// Sends the command once to the only monitor of the target's model. The caller has checked that
/// Windows sees that monitor.
pub fn send(gpus: &impl Gpus, target: Target) -> Result<(), SwitchError> {
    let packet = packet_for(target).ok_or(SwitchError::Unsupported)?;
    let mut found = Vec::new();
    let all = gpus.all();
    // Whether the driver left something out, which may be the monitor.
    let mut incomplete = all.is_none();
    for gpu in all.unwrap_or_default() {
        let connected = gpus.connected_outputs(gpu);
        incomplete |= connected.is_none();
        let connected = connected.unwrap_or_default();
        for output in (0..u32::BITS).map(|bit| 1 << bit) {
            if connected & output == 0 {
                continue;
            }
            match gpus.edid(gpu, output) {
                Some(edid) => found.extend(identify(MODELS, &edid).map(|m| (gpu, output, m))),
                None => incomplete = true,
            }
        }
    }
    let is_target = |(_, _, model): &(_, _, &Model)| model.id == target.model.id;
    let (gpu, output, _) = only_one(found, is_target).map_err(|error| match error {
        SwitchError::MonitorNotFound if !incomplete => SwitchError::NotOnNvidia,
        _ => error,
    })?;
    if gpus.write(gpu, output, packet) {
        Ok(())
    } else {
        Err(SwitchError::SendFailed)
    }
}

/// Looks for the monitors again on every call, so plugging and unplugging needs no restart.
#[cfg(target_os = "windows")]
#[derive(Default)]
pub struct NvapiLink {
    /// Loaded for the first command. Dropped after a failure, so that the next command works again
    /// after the driver was updated.
    library: std::sync::Mutex<Option<library::Nvapi>>,
}

#[cfg(target_os = "windows")]
impl MonitorLink for NvapiLink {
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
        windows_displays::connected_models()
    }

    fn switch(&self, target: Target) -> Result<(), SwitchError> {
        // NVAPI is not even loaded unless Windows sees the monitor.
        only_one(self.connected()?, |model| model.id == target.model.id)?;
        let mut library = self.library.lock().unwrap_or_else(|e| e.into_inner());
        if library.is_none() {
            *library = library::Nvapi::load();
        }
        let nvapi = library.as_ref().ok_or(SwitchError::Unsupported)?;
        let result = send(nvapi, target);
        if result.is_err() {
            *library = None;
        }
        result
    }
}

#[cfg(target_os = "windows")]
mod library {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};

    use super::{Gpus, NvEdidV3, NvI2cInfoV3, edid_request, write_request};

    type Status = i32;
    const OK: Status = 0;
    /// `NVAPI_MAX_PHYSICAL_GPUS`
    const MAX_GPUS: usize = 64;

    type QueryInterface = unsafe extern "C" fn(u32) -> *const c_void;
    type NoArguments = unsafe extern "C" fn() -> Status;
    type EnumPhysicalGpus = unsafe extern "C" fn(*mut [Gpu; MAX_GPUS], *mut u32) -> Status;
    type GetConnectedOutputs = unsafe extern "C" fn(Gpu, *mut u32) -> Status;
    type GetEdid = unsafe extern "C" fn(Gpu, u32, *mut NvEdidV3) -> Status;
    type I2cWrite = unsafe extern "C" fn(Gpu, *mut NvI2cInfoV3) -> Status;

    // From nvapi_interface.h.
    const INITIALIZE: u32 = 0x0150_E828;
    const UNLOAD: u32 = 0xD22B_DD7E;
    const ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
    const GET_CONNECTED_OUTPUTS: u32 = 0x1730_BFC9;
    const GET_EDID: u32 = 0x37D3_2E69;
    const I2C_WRITE: u32 = 0xE812_EB07;

    /// `NvPhysicalGpuHandle`
    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct Gpu(*mut c_void);

    /// NVAPI, initialized. Unloaded when dropped.
    pub struct Nvapi {
        unload: NoArguments,
        enum_physical_gpus: EnumPhysicalGpus,
        get_connected_outputs: GetConnectedOutputs,
        get_edid: GetEdid,
        i2c_write: I2cWrite,
        /// The functions above are valid while it is loaded.
        _library: Library,
    }

    impl Nvapi {
        /// `None` without an NVIDIA GPU and its driver.
        pub fn load() -> Option<Self> {
            // SAFETY: the driver installs this library in the system folder, the only place
            // searched, and nothing has to be done before it is loaded.
            let library =
                unsafe { Library::load_with_flags("nvapi64.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) }
                    .ok()?;
            // SAFETY: the types are those in nvapi.h, and each id is the one of its function in
            // nvapi_interface.h. A missing function is a null pointer, which becomes `None`.
            let (initialize, nvapi) = unsafe {
                let query = *library
                    .get::<QueryInterface>(b"nvapi_QueryInterface\0")
                    .ok()?;
                let initialize: Option<NoArguments> = std::mem::transmute(query(INITIALIZE));
                let unload: Option<NoArguments> = std::mem::transmute(query(UNLOAD));
                let gpus: Option<EnumPhysicalGpus> = std::mem::transmute(query(ENUM_PHYSICAL_GPUS));
                let outputs: Option<GetConnectedOutputs> =
                    std::mem::transmute(query(GET_CONNECTED_OUTPUTS));
                let get_edid: Option<GetEdid> = std::mem::transmute(query(GET_EDID));
                let i2c_write: Option<I2cWrite> = std::mem::transmute(query(I2C_WRITE));
                // Not a `Nvapi` yet: dropping one would unload what was never initialized.
                let parts = (unload?, gpus?, outputs?, get_edid?, i2c_write?);
                (initialize?, parts)
            };
            // SAFETY: the function takes no arguments.
            if unsafe { initialize() } != OK {
                return None;
            }
            let (unload, enum_physical_gpus, get_connected_outputs, get_edid, i2c_write) = nvapi;
            Some(Self {
                unload,
                enum_physical_gpus,
                get_connected_outputs,
                get_edid,
                i2c_write,
                _library: library,
            })
        }
    }

    impl Drop for Nvapi {
        fn drop(&mut self) {
            // SAFETY: it was initialized once in `load`, and the library is still loaded.
            unsafe { (self.unload)() };
        }
    }

    impl Gpus for Nvapi {
        type Gpu = Gpu;

        fn all(&self) -> Option<Vec<Gpu>> {
            let mut gpus = [Gpu(null_mut()); MAX_GPUS];
            let mut count = 0;
            // SAFETY: the array has the length NVAPI requires, and the count is writable.
            let status = unsafe { (self.enum_physical_gpus)(&mut gpus, &mut count) };
            (status == OK).then(|| gpus.into_iter().take(count as usize).collect())
        }

        fn connected_outputs(&self, gpu: Gpu) -> Option<u32> {
            let mut outputs = 0;
            // SAFETY: the handle comes from `all`, and the mask is writable.
            let status = unsafe { (self.get_connected_outputs)(gpu, &mut outputs) };
            (status == OK).then_some(outputs)
        }

        fn edid(&self, gpu: Gpu, output: u32) -> Option<Vec<u8>> {
            let mut request = edid_request();
            // SAFETY: the handle comes from `all`, and the request states its own version and size.
            let status = unsafe { (self.get_edid)(gpu, output, &mut request) };
            (status == OK).then(|| request.data.to_vec())
        }

        fn write(&self, gpu: Gpu, output: u32, mut packet: [u8; 7]) -> bool {
            let mut request = write_request(output, &mut packet);
            // SAFETY: the handle comes from `all`, and the packet outlives the call.
            unsafe { (self.i2c_write)(gpu, &mut request) == OK }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::mem::{offset_of, size_of};

    use super::*;
    use crate::monitor::{Connector, MODELS, Method, Model, ModelInput};

    #[test]
    fn layouts_match_the_nvapi_header() {
        assert_eq!(size_of::<NvEdidV3>(), 272);
        assert_eq!(edid_request().version, 272 | 3 << 16);
        assert_eq!(size_of::<NvI2cInfoV3>(), 64);
        assert_eq!(offset_of!(NvI2cInfoV3, device_address), 9);
        assert_eq!(offset_of!(NvI2cInfoV3, register_address), 16);
        assert_eq!(offset_of!(NvI2cInfoV3, data), 32);
        assert_eq!(offset_of!(NvI2cInfoV3, speed), 44);
        assert_eq!(offset_of!(NvI2cInfoV3, port_id), 52);
        assert_eq!(offset_of!(NvI2cInfoV3, is_port_id_set), 56);
    }

    #[test]
    fn write_request_sends_the_source_as_the_register() {
        let mut packet = [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD0, 0x9D];
        let start = packet.as_mut_ptr();
        let request = write_request(0x200, &mut packet);
        assert_eq!(request.version, 64 | 3 << 16);
        assert_eq!(request.display_mask, 0x200);
        assert_eq!(request.is_ddc_port, 1);
        assert_eq!(request.device_address, 0x6E);
        assert_eq!(request.register_address, start);
        assert_eq!(request.register_address_size, 1);
        assert_eq!(request.data, start.wrapping_add(1));
        assert_eq!(request.data_size, 6);
        assert_eq!(request.speed, 0xFFFF);
        assert_eq!(request.speed_khz, 0);
        assert_eq!(request.is_port_id_set, 0);
    }

    const LG: u16 = 0x9E9F;

    fn edid(product: u16) -> Vec<u8> {
        let mut edid = vec![0u8; 256];
        edid[..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        edid[8..10].copy_from_slice(&[0x1E, 0x6D]);
        edid[10..12].copy_from_slice(&product.to_le_bytes());
        let sum = edid.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        edid[127] = sum.wrapping_neg();
        edid
    }

    /// For each GPU, the outputs with a monitor and its EDID. Remembers what was written.
    struct FakeGpus {
        gpus: Vec<Vec<(u32, Option<Vec<u8>>)>>,
        lists_gpus: bool,
        lists_outputs: bool,
        accepts: bool,
        written: RefCell<Vec<(usize, u32, [u8; 7])>>,
    }

    impl FakeGpus {
        fn new(gpus: Vec<Vec<(u32, Option<Vec<u8>>)>>) -> Self {
            Self {
                gpus,
                lists_gpus: true,
                lists_outputs: true,
                accepts: true,
                written: RefCell::default(),
            }
        }
    }

    impl Gpus for FakeGpus {
        type Gpu = usize;

        fn all(&self) -> Option<Vec<usize>> {
            self.lists_gpus.then(|| (0..self.gpus.len()).collect())
        }

        fn connected_outputs(&self, gpu: usize) -> Option<u32> {
            let outputs = self.gpus[gpu].iter().fold(0, |mask, (bit, _)| mask | bit);
            self.lists_outputs.then_some(outputs)
        }

        fn edid(&self, gpu: usize, output: u32) -> Option<Vec<u8>> {
            let mut outputs = self.gpus[gpu].iter();
            let (_, edid) = outputs.find(|(bit, _)| *bit == output)?;
            edid.clone()
        }

        fn write(&self, gpu: usize, output: u32, packet: [u8; 7]) -> bool {
            self.written.borrow_mut().push((gpu, output, packet));
            self.accepts
        }
    }

    fn display_port() -> Target {
        Target::parse(MODELS, "45gx950a/displayPort").unwrap()
    }

    #[test]
    fn sends_once_to_the_output_of_the_model() {
        let gpus = FakeGpus::new(vec![
            vec![(1, Some(edid(0x1234)))],
            vec![
                (1, None),
                (0x100, Some(edid(0x1234))),
                (1 << 31, Some(edid(LG))),
            ],
        ]);
        assert_eq!(send(&gpus, display_port()), Ok(()));
        let packet = [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD0, 0x9D];
        assert_eq!(*gpus.written.borrow(), [(1, 1 << 31, packet)]);
    }

    #[test]
    fn sends_nothing_without_exactly_one_monitor_of_the_model() {
        let cases = [
            (vec![], SwitchError::NotOnNvidia),
            (vec![vec![]], SwitchError::NotOnNvidia),
            (
                vec![vec![(2, Some(edid(0x1234)))]],
                SwitchError::NotOnNvidia,
            ),
            // The one that cannot be read may be the monitor.
            (
                vec![vec![(1, None), (2, Some(edid(0x1234)))]],
                SwitchError::MonitorNotFound,
            ),
            (
                vec![vec![(1, Some(edid(LG)))], vec![(4, Some(edid(LG)))]],
                SwitchError::SameModelTwice,
            ),
        ];
        for (gpus, error) in cases {
            let gpus = FakeGpus::new(gpus);
            assert_eq!(send(&gpus, display_port()), Err(error));
            assert!(gpus.written.borrow().is_empty());
        }
    }

    #[test]
    fn a_driver_that_does_not_answer_says_nothing_about_the_port() {
        let connected = || FakeGpus::new(vec![vec![(1, Some(edid(LG)))]]);
        let mut no_gpus = connected();
        no_gpus.lists_gpus = false;
        let mut no_outputs = connected();
        no_outputs.lists_outputs = false;
        for gpus in [no_gpus, no_outputs] {
            let error = SwitchError::MonitorNotFound;
            assert_eq!(send(&gpus, display_port()), Err(error));
            assert!(gpus.written.borrow().is_empty());
        }
    }

    #[test]
    fn a_refused_write_is_reported_and_not_repeated() {
        let mut gpus = FakeGpus::new(vec![vec![(1, Some(edid(LG)))]]);
        gpus.accepts = false;
        assert_eq!(send(&gpus, display_port()), Err(SwitchError::SendFailed));
        assert_eq!(gpus.written.borrow().len(), 1);
    }

    #[test]
    fn models_switched_over_usb_are_refused() {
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
        let gpus = FakeGpus::new(vec![vec![(1, Some(edid(LG)))]]);
        let target = Target {
            model: &USB,
            input: &INPUTS[0],
        };
        assert_eq!(send(&gpus, target), Err(SwitchError::Unsupported));
        assert!(gpus.written.borrow().is_empty());
    }
}
