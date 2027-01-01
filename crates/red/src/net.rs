//! La red entera: un hilo que escucha los anuncios mDNS y otro por equipo, que lo lee cada
//! poco y le pasa las órdenes. Un equipo que no contesta no frena a los demás.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use mdns_sd::{IfKind, ResolvedService, ServiceDaemon, ServiceEvent};

use crate::idioma::tr;
use crate::link::Link;
use crate::model::{Change, Device, Kind};
use crate::t;

const SERVICE: &str = "_netaudio-arc._udp.local.";
const POLL: Duration = Duration::from_secs(4);
/// Tras un cambio se mira más a menudo, hasta que el equipo termina de conectar.
const SETTLING: Duration = Duration::from_millis(500);

#[derive(Clone, Default)]
pub struct Options {
    /// Solo por esta tarjeta de red (nombre o IP).
    pub interface: Option<String>,
    /// Solo los equipos simulados de este ordenador.
    pub simulated: bool,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub bad: bool,
    pub text: String,
}

enum Order {
    Route(Vec<Change>),
    Rename(Kind, u16, String),
}

struct Slot {
    device: Device,
    /// Al soltarlo, el hilo del equipo termina. None: ya no se anuncia.
    orders: Option<Sender<Order>>,
    /// Para que un hilo que ya no vale no escriba encima del nuevo.
    turn: u64,
}

struct Shared {
    slots: Mutex<BTreeMap<String, Slot>>,
    notices: Mutex<Vec<Notice>>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn say(&self, bad: bool, text: String) {
        self.notices.lock().unwrap().push(Notice { bad, text });
        (self.wake)();
    }
}

pub struct Net {
    shared: Arc<Shared>,
    mdns: ServiceDaemon,
}

impl Net {
    pub fn start(options: &Options, wake: impl Fn() + Send + Sync + 'static) -> Result<Net> {
        let mdns = ServiceDaemon::new().context(tr("no se puede escuchar mDNS", "cannot listen to mDNS"))?;
        if options.simulated {
            mdns.disable_interface(IfKind::All)?;
            mdns.enable_interface(IfKind::LoopbackV4)?;
        } else if let Some(name) = &options.interface {
            mdns.disable_interface(IfKind::All)?;
            mdns.enable_interface(name.parse::<IpAddr>().map_or_else(|_| IfKind::Name(name.clone()), IfKind::Addr))?;
        } else {
            mdns.disable_interface(IfKind::IPv6)?;
        }
        let events = mdns.browse(SERVICE)?;
        let shared = Arc::new(Shared { slots: Default::default(), notices: Default::default(), wake: Box::new(wake) });
        let (ours, simulated) = (shared.clone(), options.simulated);
        std::thread::Builder::new().name("mdns".into()).spawn(move || {
            let mut turn = 0;
            while let Ok(event) = events.recv() {
                match event {
                    ServiceEvent::ServiceResolved(service) => {
                        turn += 1;
                        found(&ours, &service, turn, simulated);
                    }
                    ServiceEvent::ServiceRemoved(_, fullname) => {
                        let name = mdns_sd::instance_name_unescaped(&fullname);
                        if let Some(slot) = ours.slots.lock().unwrap().get_mut(&name) {
                            slot.orders = None;
                            slot.device.online = false;
                            slot.device.error = Some(tr("Ya no está en la red", "No longer on the network").into());
                        }
                        (ours.wake)();
                    }
                    _ => {}
                }
            }
        })?;
        Ok(Net { shared, mdns })
    }

    /// Los equipos vistos, por nombre.
    pub fn devices(&self) -> Vec<Device> {
        self.shared.slots.lock().unwrap().values().map(|s| s.device.clone()).collect()
    }

    pub fn notices(&self) -> Vec<Notice> {
        std::mem::take(&mut self.shared.notices.lock().unwrap())
    }

    fn order(&self, device: &str, order: Order) {
        let sent = self.shared.slots.lock().unwrap().get(device).and_then(|s| s.orders.as_ref()?.send(order).ok()).is_some();
        if !sent {
            self.shared.say(true, t!("{device}: no está en la red, no se ha cambiado nada", "{device}: not on the network, nothing has been changed"));
        }
    }

    pub fn route(&self, receiver: &str, changes: Vec<Change>) {
        self.order(receiver, Order::Route(changes));
    }

    pub fn rename(&self, device: &str, kind: Kind, number: u16, name: &str) {
        self.order(device, Order::Rename(kind, number, name.to_owned()));
    }

    /// Quita de la lista los que ya no se anuncian.
    pub fn forget_absent(&self) {
        self.shared.slots.lock().unwrap().retain(|_, s| s.orders.is_some());
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        let _ = self.mdns.shutdown();
        self.shared.slots.lock().unwrap().clear();
    }
}

fn found(shared: &Arc<Shared>, service: &ResolvedService, turn: u64, simulated: bool) {
    let v4 = |ip: IpAddr| match ip {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    };
    // Los de mentira (127.0.0.1) y los de verdad no se mezclan nunca.
    // Con red redundante puede anunciar dos: siempre la misma.
    let Some(ip): Option<Ipv4Addr> = service.addresses.iter().filter_map(|a| v4(a.to_ip_addr())).filter(|ip| ip.is_loopback() == simulated).min() else { return };
    let name = mdns_sd::instance_name_unescaped(&service.fullname);
    let text = |key| service.get_property_val_str(key).unwrap_or_default().to_owned();
    let version = text("arcp_vers");
    let mut slots = shared.slots.lock().unwrap();
    let old = slots.get(&name);
    if old.is_some_and(|s| s.orders.is_some() && s.device.ip == ip && s.device.port == service.port && s.device.version == version) {
        return;
    }
    // Lo último que se supo de él sigue a la vista hasta que conteste.
    let (rx, tx, ready) = old.map(|s| (s.device.rx.clone(), s.device.tx.clone(), s.device.ready)).unwrap_or_default();
    let device = Device {
        name: name.clone(),
        ip,
        port: service.port,
        version: version.clone(),
        maker: text("mf"),
        model: text("router_info").trim_matches('"').to_owned(),
        online: false,
        ready,
        error: None,
        sample_rate: None,
        latency_ms: None,
        rx,
        tx,
    };
    let (sender, orders) = mpsc::channel();
    slots.insert(name.clone(), Slot { device, orders: Some(sender), turn });
    drop(slots);
    let (ours, port) = (shared.clone(), service.port);
    let _ = std::thread::Builder::new().name("equipo".into()).spawn(move || match Link::new(ip, port, &version) {
        Ok(link) => attend(&ours, &name, link, &orders, turn),
        Err(e) => {
            publish(&ours, &name, turn, |d| d.error = Some(format!("{e:#}")));
        }
    });
}

/// `false`: ese hilo ya no manda en el equipo.
fn publish(shared: &Shared, name: &str, turn: u64, change: impl FnOnce(&mut Device)) -> bool {
    match shared.slots.lock().unwrap().get_mut(name) {
        Some(slot) if slot.turn == turn && slot.orders.is_some() => change(&mut slot.device),
        _ => return false,
    }
    (shared.wake)();
    true
}

fn attend(shared: &Shared, name: &str, mut link: Link, orders: &Receiver<Order>, turn: u64) {
    let mut settle = Instant::now();
    let mut latency = None;
    let mut receivers = Vec::new();
    let mut first = true;
    loop {
        let reading = link.read();
        if first && reading.is_ok() {
            latency = link.latency();
            first = false;
        }
        let alive = publish(shared, name, turn, |d| match reading {
            Ok(r) => {
                receivers.clone_from(&r.rx);
                (d.rx, d.tx) = (r.rx, r.tx);
                (d.sample_rate, d.latency_ms) = (r.sample_rate, latency);
                (d.online, d.ready, d.error) = (true, true, None);
            }
            Err(e) => (d.online, d.error) = (false, Some(t!("No contesta bien: {e:#}", "Not responding properly: {e:#}"))),
        });
        if !alive {
            return;
        }
        let wait = if Instant::now() < settle { SETTLING } else { POLL };
        let mut next = match orders.recv_timeout(wait) {
            Ok(order) => Some(order),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some(order) = next {
            settle = Instant::now() + Duration::from_secs(4);
            match order {
                Order::Route(changes) => {
                    if let Err(e) = link.route(&receivers, &changes) {
                        shared.say(true, t!("{name}: no se ha podido cambiar la conexión: {e:#}", "{name}: the connection could not be changed: {e:#}"));
                    }
                }
                Order::Rename(kind, number, new) => match link.rename(kind, number, &new) {
                    Ok(()) => shared.say(false, t!("{name}: el canal {number} se llama ahora «{new}»", "{name}: channel {number} is now called “{new}”")),
                    Err(e) => shared.say(true, t!("{name}: no se ha podido cambiar el nombre: {e:#}", "{name}: the name could not be changed: {e:#}")),
                },
            }
            next = orders.try_recv().ok();
        }
    }
}
