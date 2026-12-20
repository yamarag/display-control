//! Sends commands over the I2C buses of the framebuffers, which work on Intel Macs.

use std::ffi::{c_char, c_void};
use std::ptr::null_mut;

use super::{MODELS, Method, Model, MonitorLink, SwitchError, Target, identify, switch_packet};

const EDID_WRITE_ADDRESS: u32 = 0xA0;
const EDID_READ_ADDRESS: u32 = 0xA1;
const EDID_REPLY_DELAY: u64 = 10_000_000;
const MONITOR_WRITE_ADDRESS: u32 = 0x6E;

// Values from IOKit/i2c/IOI2CInterface.h and IOKit/IOKitLib.h.
const NO_TRANSACTION: u32 = 0;
const SIMPLE_TRANSACTION: u32 = 1;
const NO_OPTIONS: u32 = 0;
const MAIN_PORT_DEFAULT: u32 = 0;
const SUCCESS: i32 = 0;

/// `IOI2CRequest` from IOKit/i2c/IOI2CInterface.h on 64-bit Macs.
#[repr(C, packed(4))]
struct IOI2CRequest {
    send_transaction_type: u32,
    reply_transaction_type: u32,
    send_address: u32,
    reply_address: u32,
    send_sub_address: u8,
    reply_sub_address: u8,
    reserved_a: [u8; 2],
    min_reply_delay: u64,
    result: i32,
    comm_flags: u32,
    pad_a: u32,
    send_bytes: u32,
    reserved_b: [u32; 2],
    pad_b: u32,
    reply_bytes: u32,
    completion: Option<unsafe extern "C" fn(*mut IOI2CRequest)>,
    send_buffer: *const u8,
    reply_buffer: *mut u8,
    reserved_c: [u32; 10],
}

/// Opaque connection to an I2C bus.
#[repr(C)]
struct IOI2CConnect {
    _private: [u8; 0],
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingServices(
        main_port: u32,
        matching: *const c_void,
        existing: *mut u32,
    ) -> i32;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IOI2CInterfaceOpen(interface: u32, options: u32, connect: *mut *mut IOI2CConnect) -> i32;
    fn IOI2CInterfaceClose(connect: *mut IOI2CConnect, options: u32) -> i32;
    fn IOI2CSendRequest(
        connect: *mut IOI2CConnect,
        options: u32,
        request: *mut IOI2CRequest,
    ) -> i32;
}

/// An IOKit object, released when dropped.
struct IoObject(u32);

impl IoObject {
    fn new(object: u32) -> Option<Self> {
        (object != 0).then_some(Self(object))
    }
}

impl Drop for IoObject {
    fn drop(&mut self) {
        // SAFETY: this value owns one reference to a valid object and is dropped once.
        unsafe { IOObjectRelease(self.0) };
    }
}

/// The I2C buses of all framebuffers.
struct Buses(IoObject);

impl Buses {
    fn find() -> Option<Self> {
        // SAFETY: the name is a valid C string.
        let matching = unsafe { IOServiceMatching(c"IOFramebufferI2CInterface".as_ptr()) };
        if matching.is_null() {
            return None;
        }
        let mut iterator = 0;
        // SAFETY: `matching` is a valid dictionary whose only reference is consumed by this call,
        // and `iterator` is valid for writing.
        let status =
            unsafe { IOServiceGetMatchingServices(MAIN_PORT_DEFAULT, matching, &mut iterator) };
        if status != SUCCESS {
            return None;
        }
        IoObject::new(iterator).map(Self)
    }
}

impl Iterator for Buses {
    type Item = IoObject;

    fn next(&mut self) -> Option<IoObject> {
        // SAFETY: `self.0` is a valid iterator. The caller owns the returned object.
        IoObject::new(unsafe { IOIteratorNext(self.0.0) })
    }
}

/// An open I2C bus, closed when dropped.
struct Bus(*mut IOI2CConnect);

impl Bus {
    fn open(service: &IoObject) -> Option<Self> {
        let mut connect = null_mut();
        // SAFETY: `service` is a valid object and `connect` is valid for writing.
        let status = unsafe { IOI2CInterfaceOpen(service.0, NO_OPTIONS, &mut connect) };
        (status == SUCCESS && !connect.is_null()).then(|| Self(connect))
    }

    fn read_edid(&self) -> Option<[u8; 128]> {
        let offset = [0x00];
        let mut edid = [0; 128];
        let request = edid_request(&offset, &mut edid);
        // SAFETY: both buffers outlive the call and have the lengths in the request.
        unsafe { self.send(request) }.then_some(edid)
    }

    fn write(&self, packet: &[u8; 7]) -> bool {
        // SAFETY: the packet outlives the call and has the length in the request.
        unsafe { self.send(write_request(packet)) }
    }

    /// Runs the request once and returns whether it succeeded.
    ///
    /// # Safety
    ///
    /// The buffers in the request must be valid for their lengths, and it must have no completion
    /// routine, so that it ends before this returns.
    unsafe fn send(&self, mut request: IOI2CRequest) -> bool {
        // SAFETY: `self.0` is open, and the caller guarantees the request.
        let status = unsafe { IOI2CSendRequest(self.0, NO_OPTIONS, &mut request) };
        status == SUCCESS && request.result == SUCCESS
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        // SAFETY: `self.0` was opened by `open` and is closed once.
        unsafe { IOI2CInterfaceClose(self.0, NO_OPTIONS) };
    }
}

fn edid_request(offset: &[u8; 1], edid: &mut [u8; 128]) -> IOI2CRequest {
    IOI2CRequest {
        reply_transaction_type: SIMPLE_TRANSACTION,
        reply_address: EDID_READ_ADDRESS,
        min_reply_delay: EDID_REPLY_DELAY,
        reply_bytes: edid.len() as u32,
        reply_buffer: edid.as_mut_ptr(),
        ..simple_write(EDID_WRITE_ADDRESS, offset)
    }
}

fn write_request(packet: &[u8; 7]) -> IOI2CRequest {
    simple_write(MONITOR_WRITE_ADDRESS, packet)
}

/// A synchronous write without a reply.
fn simple_write(address: u32, bytes: &[u8]) -> IOI2CRequest {
    IOI2CRequest {
        send_transaction_type: SIMPLE_TRANSACTION,
        reply_transaction_type: NO_TRANSACTION,
        send_address: address,
        reply_address: 0,
        send_sub_address: 0,
        reply_sub_address: 0,
        reserved_a: [0; 2],
        min_reply_delay: 0,
        result: 0,
        comm_flags: 0,
        pad_a: 0,
        send_bytes: bytes.len() as u32,
        reserved_b: [0; 2],
        pad_b: 0,
        reply_bytes: 0,
        completion: None,
        send_buffer: bytes.as_ptr(),
        reply_buffer: null_mut(),
        reserved_c: [0; 10],
    }
}

/// Opens the buses that lead to a monitor in the table.
fn find_monitors() -> Vec<(Bus, &'static Model)> {
    Buses::find()
        .into_iter()
        .flatten()
        .filter_map(|service| {
            let bus = Bus::open(&service)?;
            let model = identify(MODELS, &bus.read_edid()?)?;
            Some((bus, model))
        })
        .collect()
}

fn only_one<T>(monitors: Vec<T>, is_target: impl Fn(&T) -> bool) -> Result<T, SwitchError> {
    let mut matches = monitors.into_iter().filter(is_target);
    let first = matches.next().ok_or(SwitchError::MonitorNotFound)?;
    match matches.next() {
        None => Ok(first),
        Some(_) => Err(SwitchError::SameModelTwice),
    }
}

/// The command for the target, or `None` if its model is not switched over DDC.
fn packet_for(target: Target) -> Option<[u8; 7]> {
    let Method::Ddc { source, code, .. } = target.model.method else {
        return None;
    };
    let value = u8::try_from(target.input.value).ok()?;
    Some(switch_packet(source, code, value))
}

/// Looks for the monitors again on every call, so plugging and unplugging needs no restart.
pub struct MacFramebufferLink;

impl MonitorLink for MacFramebufferLink {
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
        Ok(find_monitors()
            .into_iter()
            .map(|(_, model)| model)
            .collect())
    }

    fn switch(&self, target: Target) -> Result<(), SwitchError> {
        let packet = packet_for(target).ok_or(SwitchError::Unsupported)?;
        let (bus, _) = only_one(find_monitors(), |(_, model)| model.id == target.model.id)?;
        if bus.write(&packet) {
            Ok(())
        } else {
            Err(SwitchError::SendFailed)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::mem::{offset_of, size_of};

    use super::*;
    use crate::monitor::{Connector, ModelInput};

    #[test]
    fn request_layout_matches_the_macos_sdk() {
        assert_eq!(size_of::<IOI2CRequest>(), 124);
        assert_eq!(offset_of!(IOI2CRequest, send_address), 8);
        assert_eq!(offset_of!(IOI2CRequest, reply_address), 12);
        assert_eq!(offset_of!(IOI2CRequest, min_reply_delay), 20);
        assert_eq!(offset_of!(IOI2CRequest, result), 28);
        assert_eq!(offset_of!(IOI2CRequest, send_bytes), 40);
        assert_eq!(offset_of!(IOI2CRequest, reply_bytes), 56);
        assert_eq!(offset_of!(IOI2CRequest, completion), 60);
        assert_eq!(offset_of!(IOI2CRequest, send_buffer), 68);
        assert_eq!(offset_of!(IOI2CRequest, reply_buffer), 76);
    }

    #[test]
    fn edid_request_reads_one_block() {
        let offset = [0x00];
        let mut edid = [0u8; 128];
        let reply = edid.as_mut_ptr();
        let request = edid_request(&offset, &mut edid);
        assert_eq!({ request.send_transaction_type }, 1);
        assert_eq!({ request.send_address }, 0xA0);
        assert_eq!({ request.send_bytes }, 1);
        assert_eq!({ request.send_buffer }, offset.as_ptr());
        assert_eq!({ request.reply_transaction_type }, 1);
        assert_eq!({ request.reply_address }, 0xA1);
        assert_eq!({ request.reply_bytes }, 128);
        assert_eq!({ request.reply_buffer }, reply);
        assert_eq!({ request.min_reply_delay }, 10_000_000);
        assert!({ request.completion }.is_none());
    }

    #[test]
    fn write_request_expects_no_reply() {
        let packet = [1u8, 2, 3, 4, 5, 6, 7];
        let request = write_request(&packet);
        assert_eq!({ request.send_transaction_type }, 1);
        assert_eq!({ request.send_address }, 0x6E);
        assert_eq!({ request.send_bytes }, 7);
        assert_eq!({ request.send_buffer }, packet.as_ptr());
        assert_eq!({ request.reply_transaction_type }, 0);
        assert_eq!({ request.reply_bytes }, 0);
        assert!({ request.reply_buffer }.is_null());
        assert!({ request.completion }.is_none());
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

    /// Switches the real monitor to this Mac. Run it only while someone is watching.
    #[test]
    #[ignore = "real monitor"]
    fn real_monitor_switches_to_usb_c() {
        let target = Target::parse(MODELS, "45gx950a/usbC").unwrap();
        assert_eq!(MacFramebufferLink.switch(target), Ok(()));
    }
}
