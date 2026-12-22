//! Sound input and output on Windows with as little delay as the devices allow.
//!
//! One thread looks after both devices. As soon as the input has something, it is passed on,
//! worked on and handed to the output, so nothing has to wait for the turn of a second thread.
//! What waits is only what lies in the buffer of the output, and the [`Client`] decides how much
//! that is.
//!
//! Each device can be shared with other programs or taken alone. Shared devices work in steps
//! of what the driver offers, mostly 10 ms and sometimes less (`IAudioClient3`). A device that is
//! taken alone mostly works in steps of 3 ms.
//!
//! The crate is empty on other systems.
#![cfg(windows)]

mod device;
mod engine;
mod format;

pub use device::{Shape, Side, Wish, default_output, is_used_by_others, software_volume};
pub use engine::{Client, Output, Stream, open};

use windows::Win32::Media::Audio as audio;
use windows::core::{Error, HRESULT};

/// Why the devices do not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Unplugged, switched off, or its settings have changed.
    Gone,
    /// Another program has it for itself.
    Busy,
    /// The privacy settings do not let programs use it.
    Denied,
    /// It cannot be used in this way.
    Unsupported,
    /// Anything else, with the number that Windows gives.
    Other(i32),
}

impl From<Error> for Fault {
    fn from(e: Error) -> Self {
        const E_ACCESSDENIED: HRESULT = HRESULT(0x8007_0005_u32 as i32);
        const E_NOTFOUND: HRESULT = HRESULT(0x8007_0490_u32 as i32);
        const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057_u32 as i32);
        match e.code() {
            audio::AUDCLNT_E_DEVICE_INVALIDATED
            | audio::AUDCLNT_E_RESOURCES_INVALIDATED
            | audio::AUDCLNT_E_SERVICE_NOT_RUNNING
            | audio::AUDCLNT_E_ENDPOINT_CREATE_FAILED
            | E_NOTFOUND => Self::Gone,
            audio::AUDCLNT_E_DEVICE_IN_USE => Self::Busy,
            E_ACCESSDENIED => Self::Denied,
            audio::AUDCLNT_E_UNSUPPORTED_FORMAT
            | audio::AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED
            | audio::AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED
            | audio::AUDCLNT_E_BUFFER_SIZE_ERROR
            | audio::AUDCLNT_E_INVALID_DEVICE_PERIOD
            | E_INVALIDARG => Self::Unsupported,
            other => Self::Other(other.0),
        }
    }
}
