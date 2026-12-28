//! Las conexiones de la red, guardadas para volver a ellas.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Change, Device, Source};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub version: u32,
    /// Por receptor y número de canal. `null`: estaba sin conectar.
    pub receivers: BTreeMap<String, BTreeMap<u16, Option<Source>>>,
}

/// Lo que cambiaría al cargarlo, para enseñarlo antes.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub changes: BTreeMap<String, Vec<Change>>,
    /// Receptores guardados que ahora no están: no se tocan.
    pub absent: Vec<String>,
    /// Emisores que hacen falta y no están: se conectarán cuando aparezcan.
    pub missing_sources: Vec<String>,
}

impl Plan {
    pub fn count(&self) -> usize {
        self.changes.values().map(Vec::len).sum()
    }
}

impl Preset {
    /// Solo los equipos que contestan: lo último sabido de uno apagado puede no ser verdad.
    pub fn capture(devices: &[Device]) -> Preset {
        let receivers = devices
            .iter()
            .filter(|d| d.online && d.ready && !d.rx.is_empty())
            .map(|d| (d.name.clone(), d.rx.iter().map(|r| (r.number, r.source.clone())).collect()))
            .collect();
        Preset { version: 1, receivers }
    }

    pub fn plan(&self, devices: &[Device]) -> Plan {
        let live = |name: &str| devices.iter().find(|d| d.name == name && d.online && d.ready);
        let mut plan = Plan::default();
        for (name, channels) in &self.receivers {
            let Some(device) = live(name) else {
                plan.absent.push(name.clone());
                continue;
            };
            let wanted = |r: &crate::model::Rx| channels.get(&r.number).filter(|w| **w != r.source).cloned();
            let changes: Vec<Change> = device.rx.iter().filter_map(|r| Some(Change { rx: r.number, source: wanted(r)? })).collect();
            for source in changes.iter().filter_map(|c| c.source.as_ref()) {
                if source.device != "." && live(&source.device).is_none() && !plan.missing_sources.contains(&source.device) {
                    plan.missing_sources.push(source.device.clone());
                }
            }
            if !changes.is_empty() {
                plan.changes.insert(name.clone(), changes);
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Rx, Status};

    fn source(device: &str, channel: &str) -> Option<Source> {
        Some(Source { device: device.into(), channel: channel.into() })
    }

    fn device(name: &str, online: bool, sources: &[Option<Source>]) -> Device {
        let rx = sources.iter().enumerate().map(|(i, s)| Rx {
            number: i as u16 + 1,
            name: String::new(),
            source: s.clone(),
            status: Status::decode(0, 0),
            media: None,
            can_rename: true,
        });
        Device {
            name: name.into(),
            ip: [127, 0, 0, 1].into(),
            port: 1,
            version: String::new(),
            maker: String::new(),
            model: String::new(),
            online,
            ready: true,
            error: None,
            sample_rate: None,
            latency_ms: None,
            rx: rx.collect(),
            tx: Vec::new(),
        }
    }

    #[test]
    fn only_what_changed() {
        let saved = Preset::capture(&[device("B", true, &[source("A", "01"), None, source("A", "03")]), device("Off", false, &[None])]);
        assert_eq!(saved.receivers.len(), 1);
        let again: Preset = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(again, saved);
        let now = [device("A", true, &[]), device("B", true, &[source("A", "01"), source("A", "02"), None])];
        let plan = again.plan(&now);
        assert_eq!(plan.changes["B"], [Change { rx: 2, source: None }, Change { rx: 3, source: source("A", "03") }]);
        assert!(plan.absent.is_empty() && plan.missing_sources.is_empty());
        assert_eq!(again.plan(&now[..1]).absent, ["B"]);
        assert_eq!(again.plan(&now[1..]).missing_sources, ["A"]);
    }
}
