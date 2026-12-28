//! Equipos Dante de mentira: contestan a las consultas de control como uno de los antiguos
//! (ARC 2.7). Sin audio, sin reloj y sin el protocolo de los modernos (2.8.9 en adelante).
//! La disposición de los mensajes sigue lo documentado por los proyectos netaudio e Inferno.

use std::collections::HashMap;
use std::net::{Ipv4Addr, UdpSocket};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

const HEADER: usize = 10;
const OK: u16 = 1;
const MORE: u16 = 0x8112;
const REJECTED: u16 = 0x0022;
const NO_FRONTEND: u16 = 0x0030;
const TX_PAGE: usize = 32;

#[derive(Clone, Debug)]
pub struct Spec {
    pub name: String,
    pub tx: usize,
    pub rx: usize,
    pub rate: u32,
    /// Receptores por respuesta: 16 lo habitual, 32 en Inferno.
    pub page: usize,
}

impl Spec {
    pub fn new(name: &str, tx: usize, rx: usize) -> Spec {
        Spec { name: name.into(), tx, rx, rate: 48_000, page: 16 }
    }
}

struct Rx {
    name: String,
    source: Option<(String, String)>,
}

struct Device {
    rate: u32,
    page: usize,
    tx: Vec<String>,
    rx: Vec<Rx>,
}

type World = Arc<Mutex<HashMap<String, Device>>>;

pub struct Sim {
    world: World,
    pub ports: Vec<(String, u16)>,
    _mdns: Option<ServiceDaemon>,
}

impl Sim {
    /// Solo en 127.0.0.1: nunca aparecen en la red de verdad.
    pub fn start(specs: &[Spec], announce: bool) -> Result<Sim> {
        let world: World = Default::default();
        let mut ports = Vec::new();
        let mdns = if announce {
            let daemon = ServiceDaemon::new()?;
            daemon.disable_interface(IfKind::All)?;
            daemon.enable_interface(IfKind::LoopbackV4)?;
            Some(daemon)
        } else {
            None
        };
        for (i, spec) in specs.iter().enumerate() {
            let device = Device {
                rate: spec.rate,
                page: spec.page,
                tx: (1..=spec.tx).map(|n| format!("{n:02}")).collect(),
                rx: (1..=spec.rx).map(|n| Rx { name: format!("{n:02}"), source: None }).collect(),
            };
            world.lock().unwrap().insert(spec.name.clone(), device);
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = socket.local_addr()?.port();
            ports.push((spec.name.clone(), port));
            if let Some(daemon) = &mdns {
                let txt = [("arcp_vers", "2.7.41"), ("arcp_min", "0.2.4"), ("router_vers", "4.0.2"), ("router_info", "Simulado"), ("mf", "PatchRed")];
                let host = format!("patchred-sim-{i}.local.");
                daemon.register(ServiceInfo::new("_netaudio-arc._udp.local.", &spec.name, &host, "127.0.0.1", port, &txt[..])?)?;
            }
            let (world, name) = (world.clone(), spec.name.clone());
            std::thread::spawn(move || {
                let mut buffer = [0u8; 2048];
                while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                    if let Some(reply) = answer(&world, &name, &buffer[..n]) {
                        let _ = socket.send_to(&reply, from);
                    }
                }
            });
        }
        Ok(Sim { world, ports, _mdns: mdns })
    }

    pub fn source(&self, device: &str, rx: usize) -> Option<(String, String)> {
        self.world.lock().unwrap()[device].rx[rx - 1].source.clone()
    }

    pub fn connect(&self, device: &str, rx: usize, from: &str, channel: &str) {
        self.world.lock().unwrap().get_mut(device).unwrap().rx[rx - 1].source = Some((from.into(), channel.into()));
    }

    pub fn name_tx(&self, device: &str, tx: usize, name: &str) {
        self.world.lock().unwrap().get_mut(device).unwrap().tx[tx - 1] = name.into();
    }

    pub fn name_rx(&self, device: &str, rx: usize, name: &str) {
        self.world.lock().unwrap().get_mut(device).unwrap().rx[rx - 1].name = name.into();
    }
}

fn word(p: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*p.get(at)?, *p.get(at + 1)?]))
}

/// Una cadena, por su posición en el paquete entero.
fn string(p: &[u8], at: u16) -> Option<String> {
    let rest = p.get(usize::from(at)..)?;
    let end = rest.iter().position(|b| *b == 0)?;
    String::from_utf8(rest[..end].to_vec()).ok()
}

fn put(b: &mut Vec<u8>, words: &[u16]) {
    b.extend(words.iter().flat_map(|w| w.to_be_bytes()));
}

/// Registros de tamaño fijo y, detrás, lo que apuntan.
struct Table {
    records: Vec<u8>,
    tail: Vec<u8>,
    base: usize,
}

impl Table {
    fn new(count: usize, size: usize) -> Table {
        Table { records: vec![count as u8, count as u8], tail: Vec::new(), base: HEADER + 2 + count * size }
    }

    fn here(&self) -> u16 {
        (self.base + self.tail.len()) as u16
    }

    fn text(&mut self, s: &str) -> u16 {
        let at = self.here();
        self.tail.extend(s.as_bytes());
        self.tail.push(0);
        at
    }

    fn format(&mut self, rate: u32) -> u16 {
        let at = self.here();
        self.tail.extend(rate.to_be_bytes());
        self.tail.extend([1, 1]);
        put(&mut self.tail, &[24, 0x400, 24, 24, 0x0e]);
        at
    }

    fn done(mut self) -> Vec<u8> {
        self.records.extend(self.tail);
        self.records
    }
}

fn answer(world: &World, me: &str, p: &[u8]) -> Option<Vec<u8>> {
    if usize::from(word(p, 2)?) != p.len() {
        return None;
    }
    let (protocol, opcode) = (word(p, 0)?, word(p, 6)?);
    let (code, body) = if matches!(protocol, 0x27ff | 0x2729) {
        content(&mut world.lock().unwrap(), me, opcode, p).unwrap_or((REJECTED, Vec::new()))
    } else {
        (NO_FRONTEND, Vec::new())
    };
    let mut out = Vec::new();
    put(&mut out, &[protocol, (HEADER + body.len()) as u16, word(p, 4)?, opcode, code]);
    out.extend(body);
    Some(out)
}

/// Desde el canal que se pide hasta donde quepa.
fn page(p: &[u8], total: usize, size: usize) -> Option<(Range<usize>, u16)> {
    let from = usize::from(word(p, 12)?).checked_sub(1)?;
    let total = match word(p, 14) {
        None | Some(0) => total,
        Some(last) => total.min(last.into()),
    };
    let end = total.min(from + size);
    Some((from.min(end)..end, if end < total { MORE } else { OK }))
}

fn content(world: &mut HashMap<String, Device>, me: &str, opcode: u16, p: &[u8]) -> Option<(u16, Vec<u8>)> {
    let device = world.get(me)?;
    match opcode {
        0x1000 => {
            let (tx, rx) = (device.tx.len() as u16, device.rx.len() as u16);
            let mut b = Vec::new();
            put(&mut b, &[0x0030, tx, rx, 4, 8, 8, 32, 32, tx + rx, 1, 1, 0, 0, 0, 0, 0, 0]);
            Some((OK, b))
        }
        0x1002 => Some((OK, [me.as_bytes(), &[0]].concat())),
        0x2000 => {
            let (range, code) = page(p, device.tx.len(), TX_PAGE)?;
            let mut t = Table::new(range.len(), 8);
            let format = t.format(device.rate);
            for i in range {
                let name = t.text(&format!("{:02}", i + 1));
                put(&mut t.records, &[i as u16 + 1, 7, format, name]);
            }
            Some((code, t.done()))
        }
        0x2010 => {
            let (range, code) = page(p, device.tx.len(), TX_PAGE)?;
            let mut t = Table::new(range.len(), 6);
            for i in range {
                let name = t.text(&device.tx[i]);
                put(&mut t.records, &[i as u16 + 1, i as u16 + 1, name]);
            }
            Some((code, t.done()))
        }
        0x3000 => {
            let (range, code) = page(p, device.rx.len(), device.page)?;
            let mut t = Table::new(range.len(), 20);
            let format = t.format(device.rate);
            for i in range {
                let rx = &device.rx[i];
                let (mut channel, mut host, mut status) = (0, 0, [0, 0]);
                if let Some((from, name)) = &rx.source {
                    (channel, host) = (t.text(name), t.text(from));
                    status = match world.get(if from == "." { me } else { from }) {
                        None => [0, 0x0001],
                        Some(d) if d.rate != device.rate => [0x0101, 0x0010],
                        Some(d) if d.tx.iter().enumerate().any(|(n, t)| t == name || format!("{:02}", n + 1) == *name) => [0x0101, 0x0009],
                        Some(_) => [0x0101, 0x0005],
                    };
                }
                let name = t.text(&rx.name);
                put(&mut t.records, &[i as u16 + 1, 6, format, channel, host, name, status[0], status[1], 0, 0]);
            }
            Some((code, t.done()))
        }
        0x3010 => {
            let mut changes = Vec::new();
            for n in 0..usize::from(*p.get(11)?) {
                let at = 12 + n * 6;
                let (rx, channel, host) = (word(p, at)?, word(p, at + 2)?, word(p, at + 4)?);
                let source = if channel == 0 || host == 0 { None } else { Some((string(p, host)?, string(p, channel)?)) };
                changes.push((usize::from(rx).checked_sub(1)?, source));
            }
            let device = world.get_mut(me)?;
            if changes.iter().any(|(i, _)| *i >= device.rx.len()) {
                return None;
            }
            for (i, source) in changes {
                device.rx[i].source = source;
            }
            Some((OK, Vec::new()))
        }
        0x3014 => {
            let device = world.get_mut(me)?;
            for n in 0..usize::from(word(p, 10)?) {
                device.rx.get_mut(usize::from(word(p, 14 + n * 4)?).checked_sub(1)?)?.source = None;
            }
            Some((OK, Vec::new()))
        }
        0x2013 => {
            let (channel, name) = (usize::from(word(p, 14)?), string(p, word(p, 16)?)?);
            *world.get_mut(me)?.tx.get_mut(channel.checked_sub(1)?)? = name;
            Some((OK, vec![0, 0]))
        }
        0x3001 => {
            let (channel, name) = (usize::from(word(p, 12)?), string(p, word(p, 14)?)?);
            world.get_mut(me)?.rx.get_mut(channel.checked_sub(1)?)?.name = name;
            Some((OK, Vec::new()))
        }
        _ => None,
    }
}
