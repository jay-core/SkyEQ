//! What SkyEQ knows about PipeWire's graph (card R-3): the outputs, their
//! devices and routes, and the links. Filled by the registry listener, read
//! by the routing rules and to tell the window where the sound goes.

use std::collections::HashMap;

use skyeq_backend_api::DeviceKind;
use skyeq_backend_api::host::{OutputChoice, OutputInfo};

/// An output (a node of class `Audio/Sink`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sink {
    /// `node.name`: stable across restarts.
    pub(crate) name: String,
    /// `node.description`.
    pub(crate) description: String,
    /// The device behind it; `None` for a virtual output.
    pub(crate) device: Option<u32>,
    /// `card.profile.device`: which of the device's routes is its own.
    pub(crate) profile_device: Option<i32>,
}

/// A device's active route (speakers, headphone jack, HDMI …).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Route {
    /// `name`, as `[Out] Headphones` or `analog-output-headphones`.
    pub(crate) name: String,
    /// `description`, as `Headphones`.
    pub(crate) description: String,
    /// The profile device it belongs to.
    pub(crate) profile_device: i32,
}

/// One of a device's output routes from its `EnumRoute` list: a port you can
/// pick (the speakers, the headphone jack, an HDMI output …).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Port {
    /// Its index among the device's routes: what picking it sends back.
    pub(crate) index: i32,
    /// `name`, as `[Out] Speaker`.
    pub(crate) name: String,
    /// `description`, as `Speaker`.
    pub(crate) description: String,
    /// False when the system says nothing is connected to it.
    pub(crate) usable: bool,
    /// The profile devices it can play on.
    pub(crate) devices: Vec<i32>,
}

/// An audio device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Device {
    /// `device.description`, as `Tiger Lake-LP … Audio Controller`.
    pub(crate) description: Option<String>,
    /// `device.api`: `alsa`, `bluez5` …
    pub(crate) api: Option<String>,
    /// `device.bus`: `pci`, `usb`, `bluetooth` …
    pub(crate) bus: Option<String>,
    /// `device.form-factor`: `headphone`, `headset`, `speaker` …
    pub(crate) form_factor: Option<String>,
    /// Its active output routes.
    pub(crate) routes: Vec<Route>,
    /// Every output route it has, active or not.
    pub(crate) ports: Vec<Port>,
}

/// The port a device must switch to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PortSwitch {
    /// The device's id.
    pub(crate) device: u32,
    /// The port's index among the device's routes.
    pub(crate) index: i32,
    /// The profile device it plays on.
    pub(crate) profile_device: i32,
}

/// What picking an output changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pick {
    /// The output SkyEQ sends to.
    pub(crate) sink: String,
    /// The port to switch to, when it is not the active one already.
    pub(crate) port: Option<PortSwitch>,
}

/// The graph, as far as SkyEQ needs it.
#[derive(Debug, Default)]
pub(crate) struct Graph {
    /// Outputs, by node id.
    pub(crate) sinks: HashMap<u32, Sink>,
    /// Devices, by id.
    pub(crate) devices: HashMap<u32, Device>,
    /// Links, by id: (output node, input node).
    pub(crate) links: HashMap<u32, (u32, u32)>,
}

impl Graph {
    /// True if `name` is a real output: one with a device behind it.
    pub(crate) fn real(&self, name: &str) -> bool {
        self.sinks
            .values()
            .any(|s| s.name == name && s.device.is_some())
    }

    /// The node ids `node` sends to.
    pub(crate) fn peers(&self, node: u32) -> Vec<u32> {
        let mut peers: Vec<u32> = self
            .links
            .values()
            .filter(|(from, _)| *from == node)
            .map(|(_, to)| *to)
            .collect();
        peers.sort_unstable();
        peers.dedup();
        peers
    }

    /// Where `node` (SkyEQ's playback stream) sends its sound.
    pub(crate) fn output_of(&self, node: u32) -> Option<OutputInfo> {
        let sink = self
            .peers(node)
            .into_iter()
            .find_map(|p| self.sinks.get(&p))?;
        let device = sink.device.and_then(|d| self.devices.get(&d));
        let route = device.and_then(|d| {
            d.routes
                .iter()
                .find(|r| Some(r.profile_device) == sink.profile_device)
        });
        let kind = kind(device, route.map(|r| r.name.as_str()));
        let (id, label) = match route {
            Some(r) => (format!("{}#{}", sink.name, r.name), r.description.clone()),
            None => (sink.name.clone(), sink.description.clone()),
        };
        Some(OutputInfo { id, label, kind })
    }

    /// The ports `sink` can play on.
    fn ports_of(&self, sink: &Sink) -> Vec<&Port> {
        let device = sink.device.and_then(|d| self.devices.get(&d));
        match (device, sink.profile_device) {
            (Some(device), Some(profile)) => device
                .ports
                .iter()
                .filter(|p| p.devices.contains(&profile))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Every output you can pick: each real output on each of its ports, the
    /// ones with nothing connected last. `node` is SkyEQ's stream, to mark
    /// where it plays now.
    pub(crate) fn choices(&self, node: u32) -> Vec<OutputChoice> {
        let current = self.output_of(node).map(|o| o.id);
        let mut rows: Vec<(&str, i32, OutputChoice)> = Vec::new();
        for sink in self.sinks.values() {
            let Some(device_id) = sink.device else {
                continue;
            };
            let device = self.devices.get(&device_id);
            let named = device
                .and_then(|d| d.description.clone())
                .unwrap_or_default();
            let mut row = |id: String, label: &str, route: Option<&str>, usable: bool, index| {
                let choice = OutputChoice {
                    current: current.as_deref() == Some(id.as_str()),
                    id,
                    label: label.to_owned(),
                    device: named.clone(),
                    kind: kind(device, route),
                    usable,
                };
                rows.push((sink.name.as_str(), index, choice));
            };
            let ports = self.ports_of(sink);
            if ports.is_empty() {
                row(sink.name.clone(), &sink.description, None, true, -1);
            }
            for port in ports {
                let id = format!("{}#{}", sink.name, port.name);
                row(
                    id,
                    &port.description,
                    Some(&port.name),
                    port.usable,
                    port.index,
                );
            }
        }
        rows.sort_by(|a, b| (!a.2.usable, a.0, a.1).cmp(&(!b.2.usable, b.0, b.1)));
        rows.into_iter().map(|(_, _, choice)| choice).collect()
    }

    /// What picking the output `id` (an [`OutputChoice::id`]) changes;
    /// `None` if there is no such output or nothing is connected to it.
    pub(crate) fn pick(&self, id: &str) -> Option<Pick> {
        self.sinks.values().find_map(|sink| {
            let device = sink.device?;
            let ports = self.ports_of(sink);
            if ports.is_empty() {
                return (id == sink.name).then(|| Pick {
                    sink: sink.name.clone(),
                    port: None,
                });
            }
            let wanted = id.strip_prefix(sink.name.as_str())?.strip_prefix('#')?;
            let port = ports.into_iter().find(|p| p.name == wanted && p.usable)?;
            let profile = sink.profile_device?;
            let active = self.devices.get(&device).is_some_and(|d| {
                d.routes
                    .iter()
                    .any(|r| r.profile_device == profile && r.name == port.name)
            });
            Some(Pick {
                sink: sink.name.clone(),
                port: (!active).then_some(PortSwitch {
                    device,
                    index: port.index,
                    profile_device: profile,
                }),
            })
        })
    }
}

/// What kind of output a device and route are, from what the system says.
pub(crate) fn kind(device: Option<&Device>, route: Option<&str>) -> DeviceKind {
    let has = |value: Option<&str>, words: &[&str]| {
        value.is_some_and(|v| {
            let v = v.to_ascii_lowercase();
            words.iter().any(|w| v.contains(w))
        })
    };
    let api = device.and_then(|d| d.api.as_deref());
    let bus = device.and_then(|d| d.bus.as_deref());
    if has(api, &["bluez"]) || has(bus, &["bluetooth"]) {
        DeviceKind::Bluetooth
    } else if has(bus, &["usb"]) {
        DeviceKind::Usb
    } else if has(route, &["hdmi", "displayport"]) {
        DeviceKind::Display
    } else if has(route, &["headphone", "headset"]) {
        DeviceKind::Headphones
    } else if has(route, &["speaker"]) {
        DeviceKind::BuiltIn
    } else {
        DeviceKind::Other
    }
}

/// The `name` in a default-output value such as `{"name":"alsa_output.x"}`.
/// `None` for anything else.
pub(crate) fn name_in(value: &str) -> Option<String> {
    let rest = value.trim().strip_prefix('{')?.trim_start();
    let rest = rest.strip_prefix("\"name\"")?.trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let mut chars = rest.strip_prefix('"')?.chars();
    let mut name = String::new();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => name.push(chars.next()?),
            c => name.push(c),
        }
    }
    let tail = chars.as_str().trim_start();
    (tail.starts_with('}') || tail.starts_with(',')).then_some(name)
}

/// A default-output value naming `name`.
pub(crate) fn name_value(name: &str) -> String {
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!("{{\"name\":\"{escaped}\"}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(api: &str, bus: &str) -> Device {
        Device {
            api: Some(api.to_owned()),
            bus: Some(bus.to_owned()),
            ..Device::default()
        }
    }

    fn port(index: i32, name: &str, usable: bool, devices: &[i32]) -> Port {
        Port {
            index,
            name: format!("[Out] {name}"),
            description: name.to_owned(),
            usable,
            devices: devices.to_vec(),
        }
    }

    fn sink(name: &str, device: Option<u32>, profile_device: Option<i32>) -> Sink {
        Sink {
            name: name.to_owned(),
            description: name.to_owned(),
            device,
            profile_device,
        }
    }

    /// A laptop on its headphones: one card with a speaker, a headphone jack
    /// and an HDMI output with no screen, earbuds, and SkyEQ's own output.
    /// SkyEQ's stream (node 7) plays to the jack.
    fn laptop() -> Graph {
        let mut g = Graph::default();
        g.devices.insert(
            50,
            Device {
                description: Some("Audio Controller".to_owned()),
                routes: vec![Route {
                    name: "[Out] Headphones".to_owned(),
                    description: "Headphones".to_owned(),
                    profile_device: 3,
                }],
                ports: vec![
                    port(2, "HDMI1", false, &[2]),
                    port(3, "Speaker", true, &[3]),
                    port(4, "Headphones", true, &[3]),
                ],
                ..device("alsa", "pci")
            },
        );
        g.devices.insert(
            70,
            Device {
                description: Some("Earbuds".to_owned()),
                ..device("bluez5", "bluetooth")
            },
        );
        g.sinks
            .insert(58, sink("alsa_output.card", Some(50), Some(3)));
        g.sinks
            .insert(57, sink("alsa_output.hdmi1", Some(50), Some(2)));
        g.sinks
            .insert(71, sink("bluez_output.buds", Some(70), None));
        g.sinks.insert(90, sink("skyeq_sink", None, None));
        g.links.insert(100, (7, 58));
        g
    }

    #[test]
    fn every_real_output_is_offered_on_each_of_its_ports() {
        let choices = laptop().choices(7);
        let ids: Vec<&str> = choices.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "alsa_output.card#[Out] Speaker",
                "alsa_output.card#[Out] Headphones",
                "bluez_output.buds",
                "alsa_output.hdmi1#[Out] HDMI1",
            ]
        );
        let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Speaker", "Headphones", "bluez_output.buds", "HDMI1"]
        );
        let kinds: Vec<DeviceKind> = choices.iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            [
                DeviceKind::BuiltIn,
                DeviceKind::Headphones,
                DeviceKind::Bluetooth,
                DeviceKind::Display,
            ]
        );
        let current: Vec<bool> = choices.iter().map(|c| c.current).collect();
        assert_eq!(current, [false, true, false, false]);
        let usable: Vec<bool> = choices.iter().map(|c| c.usable).collect();
        assert_eq!(usable, [true, true, true, false]);
        assert_eq!(choices[0].device, "Audio Controller");
        // The one playing has the identity the window keeps its sound by.
        assert_eq!(
            laptop().output_of(7).map(|o| o.id).as_deref(),
            Some(choices[1].id.as_str())
        );
    }

    #[test]
    fn picking_switches_the_port_only_when_needed() {
        let g = laptop();
        let card = |port| Pick {
            sink: "alsa_output.card".to_owned(),
            port,
        };
        assert_eq!(
            g.pick("alsa_output.card#[Out] Speaker"),
            Some(card(Some(PortSwitch {
                device: 50,
                index: 3,
                profile_device: 3,
            })))
        );
        assert_eq!(
            g.pick("alsa_output.card#[Out] Headphones"),
            Some(card(None))
        );
        assert_eq!(
            g.pick("bluez_output.buds"),
            Some(Pick {
                sink: "bluez_output.buds".to_owned(),
                port: None,
            })
        );
        // Nothing connected, not real, no port named, no such port.
        for id in [
            "alsa_output.hdmi1#[Out] HDMI1",
            "skyeq_sink",
            "alsa_output.card",
            "alsa_output.card#[Out] Line",
            "alsa_output.car#[Out] Speaker",
        ] {
            assert_eq!(g.pick(id), None, "{id}");
        }
    }

    #[test]
    fn kinds_follow_what_the_system_says() {
        let pci = device("alsa", "pci");
        assert_eq!(
            kind(Some(&pci), Some("[Out] Headphones")),
            DeviceKind::Headphones
        );
        assert_eq!(
            kind(Some(&pci), Some("analog-output-speaker")),
            DeviceKind::BuiltIn
        );
        assert_eq!(kind(Some(&pci), Some("[Out] HDMI1")), DeviceKind::Display);
        assert_eq!(
            kind(Some(&pci), Some("analog-output-lineout")),
            DeviceKind::Other
        );
        let bt = device("bluez5", "bluetooth");
        assert_eq!(kind(Some(&bt), None), DeviceKind::Bluetooth);
        let usb = device("alsa", "usb");
        assert_eq!(
            kind(Some(&usb), Some("analog-output-headphones")),
            DeviceKind::Usb
        );
        assert_eq!(kind(None, None), DeviceKind::Other);
    }

    #[test]
    fn default_output_values_round_trip() {
        assert_eq!(
            name_in(r#"{"name":"alsa_output.x"}"#).as_deref(),
            Some("alsa_output.x")
        );
        assert_eq!(name_in(r#"{ "name" : "a\"b" }"#).as_deref(), Some("a\"b"));
        assert_eq!(name_in("alsa_output.x"), None);
        assert_eq!(name_in(r#"{"name":"cut"#), None);
        let odd = "odd \"name\\";
        assert_eq!(name_in(&name_value(odd)).as_deref(), Some(odd));
    }

    #[test]
    fn the_output_is_where_the_link_goes() {
        let mut g = Graph::default();
        g.devices.insert(
            50,
            Device {
                routes: vec![Route {
                    name: "[Out] Headphones".to_owned(),
                    description: "Headphones".to_owned(),
                    profile_device: 3,
                }],
                ..device("alsa", "pci")
            },
        );
        g.sinks.insert(
            58,
            Sink {
                name: "alsa_output.card".to_owned(),
                description: "Speaker + Headphones".to_owned(),
                device: Some(50),
                profile_device: Some(3),
            },
        );
        g.sinks.insert(
            90,
            Sink {
                name: "skyeq_sink".to_owned(),
                ..Sink::default()
            },
        );
        assert!(g.real("alsa_output.card"));
        assert!(!g.real("skyeq_sink"));
        assert_eq!(g.output_of(7), None);
        // Two links (left and right) to the same output.
        g.links.insert(100, (7, 58));
        g.links.insert(101, (7, 58));
        assert_eq!(
            g.output_of(7),
            Some(OutputInfo {
                id: "alsa_output.card#[Out] Headphones".to_owned(),
                label: "Headphones".to_owned(),
                kind: DeviceKind::Headphones,
            })
        );
    }
}
