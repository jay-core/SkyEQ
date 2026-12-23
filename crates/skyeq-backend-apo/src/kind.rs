//! What kind of output Windows means (card R-17).

use skyeq_backend_api::DeviceKind;

/// Windows' form factors that SkyEQ tells apart.
const HEADPHONES: u32 = 3;
const HEADSET: u32 = 5;
const DISPLAY: u32 = 9;
const SPEAKERS: u32 = 1;

/// The kind of an output of this `form` factor on this `bus`.
#[must_use]
pub fn kind_of(form: u32, bus: &str) -> DeviceKind {
    let bus = bus.to_ascii_uppercase();
    match form {
        _ if bus.starts_with("BTH") => DeviceKind::Bluetooth,
        _ if bus == "USB" => DeviceKind::Usb,
        DISPLAY => DeviceKind::Display,
        HEADPHONES | HEADSET => DeviceKind::Headphones,
        SPEAKERS if bus == "HDAUDIO" || bus == "INTELAUDIO" => DeviceKind::BuiltIn,
        _ => DeviceKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_follow_the_bus_and_the_form() {
        let cases = [
            (SPEAKERS, "HDAUDIO", DeviceKind::BuiltIn),
            (SPEAKERS, "INTELAUDIO", DeviceKind::BuiltIn),
            (HEADPHONES, "HDAUDIO", DeviceKind::Headphones),
            (HEADPHONES, "BTHENUM", DeviceKind::Bluetooth),
            (HEADSET, "BthHFEnum", DeviceKind::Bluetooth),
            (SPEAKERS, "USB", DeviceKind::Usb),
            (DISPLAY, "HDAUDIO", DeviceKind::Display),
            (SPEAKERS, "ROOT", DeviceKind::Other),
            (u32::MAX, "", DeviceKind::Other),
        ];
        for (form, bus, kind) in cases {
            assert_eq!(kind_of(form, bus), kind, "{form} on {bus}");
        }
    }
}
