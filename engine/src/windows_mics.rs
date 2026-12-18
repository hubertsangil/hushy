//! Reads and changes the default recording devices on Windows.

use std::ffi::c_void;
use std::str::FromStr;

use windows::Win32::Media::Audio::{
    ERole, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications, eConsole,
    eMultimedia,
};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToBSTR};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    STGM_READ,
};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

use crate::DefaultMics;

/// Windows has no documented way to change a default device. This is the
/// interface the Sound control panel itself uses; only one method is called,
/// the rest hold its place in the table.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn get_mix_format(&self) -> HRESULT;
    unsafe fn get_device_format(&self) -> HRESULT;
    unsafe fn reset_device_format(&self) -> HRESULT;
    unsafe fn set_device_format(&self) -> HRESULT;
    unsafe fn get_processing_period(&self) -> HRESULT;
    unsafe fn set_processing_period(&self) -> HRESULT;
    unsafe fn get_share_mode(&self) -> HRESULT;
    unsafe fn set_share_mode(&self) -> HRESULT;
    unsafe fn get_property_value(&self) -> HRESULT;
    unsafe fn set_property_value(&self) -> HRESULT;
    unsafe fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// COM must be ready on the calling thread. It is left initialized, and an
/// earlier choice of threading model is as good as this one.
fn com() {
    thread_local!(static READY: () = {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    });
    READY.with(|_| {});
}

fn default_mic(role: ERole) -> Option<String> {
    com();
    unsafe {
        let devices: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let raw = devices
            .GetDefaultAudioEndpoint(eCapture, role)
            .ok()?
            .GetId()
            .ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        // The same form as `Device::id`.
        id.map(|id| format!("{}:{id}", cpal::HostId::Wasapi))
    }
}

pub(crate) fn get() -> DefaultMics {
    DefaultMics {
        device: default_mic(eConsole),
        communications: default_mic(eCommunications),
    }
}

pub(crate) fn set(mics: &DefaultMics) -> Result<(), String> {
    com();
    let policy: IPolicyConfig = unsafe { CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL) }
        .map_err(|error| error.to_string())?;
    let chosen = [
        (&mics.device, &[eConsole, eMultimedia][..]),
        (&mics.communications, &[eCommunications][..]),
    ];
    for (id, roles) in chosen {
        let Some(id) = id else { continue };
        let id = cpal::DeviceId::from_str(id).map_err(|error| error.to_string())?;
        let id = HSTRING::from(id.id());
        for &role in roles {
            unsafe { policy.set_default_endpoint(PCWSTR(id.as_ptr()), role) }
                .ok()
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Bluetooth microphones are hands-free ones: their device comes from the
/// Bluetooth hands-free enumerator ("BTHHFENUM", or "BTHENUM" with the
/// combined Bluetooth audio of Windows 11), which one of the endpoint's
/// properties names, or the name says "Hands-Free". All the properties are
/// looked through, as which one names the device is not documented.
pub(crate) fn hands_free(id: &str) -> bool {
    com();
    let Ok(id) = cpal::DeviceId::from_str(id) else {
        return false;
    };
    let texts = unsafe { property_texts(&HSTRING::from(id.id())) }.unwrap_or_default();
    texts.iter().any(|text| {
        let upper = text.to_uppercase();
        upper.contains("BTHHFENUM")
            || upper.contains("BTHENUM\\")
            || crate::system::hands_free_name(text)
    })
}

/// Every property of an endpoint that reads as text.
unsafe fn property_texts(id: &HSTRING) -> windows::core::Result<Vec<String>> {
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
    let store = unsafe { devices.GetDevice(PCWSTR(id.as_ptr()))?.OpenPropertyStore(STGM_READ) }?;
    let mut texts = Vec::new();
    for index in 0..unsafe { store.GetCount() }? {
        let mut key = PROPERTYKEY::default();
        if unsafe { store.GetAt(index, &mut key) }.is_err() {
            continue;
        }
        let Ok(mut value) = (unsafe { store.GetValue(&key) }) else {
            continue;
        };
        if let Ok(text) = unsafe { PropVariantToBSTR(&value) } {
            texts.push(text.to_string());
        }
        let _ = unsafe { PropVariantClear(&mut value) };
    }
    Ok(texts)
}

/// Its installer writes this key, which any user can read.
pub(crate) fn equalizer_apo() -> bool {
    windows_registry::LOCAL_MACHINE
        .open("SOFTWARE\\EqualizerAPO")
        .is_ok()
}
