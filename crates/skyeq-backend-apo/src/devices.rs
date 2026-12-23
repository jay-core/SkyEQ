//! Windows' outputs, through `outputs.cpp` (card R-17).
#![allow(unsafe_code, reason = "calls SkyEQ's own C functions in outputs.cpp")]

/// Outputs read at most.
const ROOM: u32 = 64;

#[repr(C)]
#[derive(Clone, Copy)]
struct Raw {
    id: [u16; 256],
    label: [u16; 256],
    device: [u16; 256],
    bus: [u16; 64],
    form: u32,
    rate: u32,
    channels: u32,
    is_default: u32,
}

unsafe extern "C" {
    fn skyeq_outputs(out: *mut Raw, room: u32, count: *mut u32) -> i32;
    fn skyeq_output_peak(id: *const u16) -> f32;
}

/// An output that is connected and on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Device {
    /// Windows' identity for it, the same after a restart.
    pub(crate) id: String,
    /// Its port, as `Speakers`.
    pub(crate) label: String,
    /// The device it belongs to.
    pub(crate) maker: String,
    /// The bus it is on, as `HDAUDIO`.
    pub(crate) bus: String,
    /// Windows' form factor.
    pub(crate) form: u32,
    /// The rate it is set to, Hz.
    pub(crate) rate: u32,
    /// The channels it is set to.
    pub(crate) channels: u32,
    /// Windows' default output.
    pub(crate) is_default: bool,
}

impl Device {
    /// The name of its key under `MMDevices\Audio\Render`.
    pub(crate) fn key(&self) -> &str {
        self.id.rsplit_once('.').map_or(&self.id, |(_, key)| key)
    }

    /// Its name for the window, as `Speakers (Realtek Audio)`.
    pub(crate) fn name(&self) -> String {
        if self.maker.is_empty() {
            self.label.clone()
        } else {
            format!("{} ({})", self.label, self.maker)
        }
    }
}

fn text(units: &[u16]) -> String {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(units.get(..end).unwrap_or_default())
}

/// The outputs that are connected and on.
///
/// # Errors
/// Windows' error number when the audio service does not answer.
pub(crate) fn outputs() -> Result<Vec<Device>, i32> {
    let mut found: Vec<Raw> = Vec::with_capacity(ROOM as usize);
    let mut count = 0;
    let hr = unsafe { skyeq_outputs(found.as_mut_ptr(), ROOM, &raw mut count) };
    if hr < 0 {
        return Err(hr);
    }
    unsafe { found.set_len(count.min(ROOM) as usize) };
    Ok(found
        .iter()
        .map(|r| Device {
            id: text(&r.id),
            label: text(&r.label),
            maker: text(&r.device),
            bus: text(&r.bus),
            form: r.form,
            rate: r.rate,
            channels: r.channels,
            is_default: r.is_default != 0,
        })
        .collect())
}

/// How loud the output `id` plays now, 0 to 1.
pub(crate) fn peak(id: &str) -> f32 {
    let id: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    unsafe { skyeq_output_peak(id.as_ptr()) }
}
