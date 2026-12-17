//! Makes the virtual cable's microphone the default while Hushy feeds the cable,
//! and puts the previous one back afterwards.

use crate::{DefaultMics, Devices};

/// Makes `cable` both default microphones. `previous` is where the ones it
/// replaces are remembered, and is saved through `remember` before any change,
/// so that a sudden stop cannot lose them. Where the cable already was the
/// default, `input`, the microphone Hushy listens to, stands in for it.
pub(crate) fn take(
    devices: &dyn Devices,
    cable: &str,
    input: &str,
    previous: &mut Option<DefaultMics>,
    remember: impl FnOnce(&Option<DefaultMics>) -> Result<(), String>,
) -> Result<(), String> {
    let now = devices.default_mics();
    // What was remembered earlier stays: the cable is never its own predecessor.
    let other = |mic: Option<String>| mic.filter(|id| id != cable);
    let saved = previous.clone().unwrap_or_default();
    let stand_in = other(Some(input.to_owned()));
    let replaced = Some(DefaultMics {
        device: other(now.device.clone())
            .or(saved.device)
            .or(stand_in.clone()),
        communications: other(now.communications.clone())
            .or(saved.communications)
            .or(stand_in),
    });
    if *previous != replaced {
        *previous = replaced;
        remember(previous)?;
    }
    let wanted = DefaultMics {
        device: Some(cable.to_owned()),
        communications: Some(cable.to_owned()),
    };
    if now == wanted {
        return Ok(());
    }
    devices.set_default_mics(&wanted)
}

/// Puts back the remembered microphones, except where the user has since chosen
/// something other than `cable`.
pub(crate) fn restore(
    devices: &dyn Devices,
    cable: &str,
    previous: &mut Option<DefaultMics>,
) -> Result<(), String> {
    let Some(saved) = previous else {
        return Ok(());
    };
    let now = devices.default_mics();
    let still_ours = |current: Option<String>, saved: &Option<String>| {
        saved.clone().filter(|_| current.as_deref() == Some(cable))
    };
    devices.set_default_mics(&DefaultMics {
        device: still_ours(now.device, &saved.device),
        communications: still_ours(now.communications, &saved.communications),
    })?;
    *previous = None;
    Ok(())
}
