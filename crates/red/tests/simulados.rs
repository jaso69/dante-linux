//! Contra equipos simulados. Que esto pase no demuestra que un equipo real conteste igual.

use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use patchred_red::{Change, Health, Kind, Link, Net, Options, Source};
use patchred_sim::{Sim, Spec};

fn link(sim: &Sim, name: &str) -> Link {
    let port = sim.ports.iter().find(|(n, _)| n == name).unwrap().1;
    Link::new(Ipv4Addr::LOCALHOST, port, "2.7.41").unwrap()
}

fn from(device: &str, channel: &str) -> Option<Source> {
    Some(Source { device: device.into(), channel: channel.into() })
}

#[test]
fn reads_more_than_one_page() {
    let sim = Sim::start(&[Spec::new("Grande", 64, 64)], false).unwrap();
    sim.name_tx("Grande", 50, "Coro");
    let r = link(&sim, "Grande").read().unwrap();
    assert_eq!((r.rx.len(), r.tx.len(), r.sample_rate), (64, 64, Some(48_000)));
    assert_eq!((r.tx[49].name.as_str(), r.tx[49].factory.as_str()), ("Coro", "50"));
    assert_eq!(r.rx[63].number, 64);
}

/// Como lo hace Inferno.
#[test]
fn reads_pages_of_32_receivers() {
    let mut spec = Spec::new("Paginas", 0, 40);
    spec.page = 32;
    let sim = Sim::start(&[spec], false).unwrap();
    sim.connect("Paginas", 40, "Apagado", "07");
    let rx = link(&sim, "Paginas").read().unwrap().rx;
    assert_eq!((rx.len(), rx[39].number, rx[39].source.clone()), (40, 40, from("Apagado", "07")));
}

#[test]
fn only_receives_or_only_sends() {
    let sim = Sim::start(&[Spec::new("Solo-RX", 0, 4), Spec::new("Solo-TX", 4, 0)], false).unwrap();
    let (a, b) = (link(&sim, "Solo-RX").read().unwrap(), link(&sim, "Solo-TX").read().unwrap());
    assert_eq!((a.rx.len(), a.tx.len(), b.rx.len(), b.tx.len()), (4, 0, 0, 4));
}

#[test]
fn connects_and_disconnects() {
    let sim = Sim::start(&[Spec::new("A", 40, 0), Spec::new("B", 0, 40)], false).unwrap();
    let mut b = link(&sim, "B");
    let rx = b.read().unwrap().rx;
    // Más de los 16 que caben en un mensaje.
    let all: Vec<Change> = (1..=40).map(|n| Change { rx: n, source: from("A", &format!("{n:02}")) }).collect();
    b.route(&rx, &all).unwrap();
    let rx = b.read().unwrap().rx;
    assert!(rx.iter().all(|r| r.status.health == Health::Good && r.source == from("A", &format!("{:02}", r.number))));
    b.route(&rx, &[Change { rx: 3, source: None }, Change { rx: 4, source: from("A", "09") }]).unwrap();
    assert_eq!(sim.source("B", 3), None);
    assert_eq!(sim.source("B", 4), Some(("A".into(), "09".into())));
    assert_eq!(sim.source("B", 5), Some(("A".into(), "05".into())));
}

#[test]
fn tells_why_it_fails() {
    let mut other = Spec::new("A44", 1, 0);
    other.rate = 44_100;
    let sim = Sim::start(&[other, Spec::new("A", 1, 0), Spec::new("B", 0, 4)], false).unwrap();
    sim.connect("B", 1, "Apagado", "01");
    sim.connect("B", 2, "A", "No-existe");
    sim.connect("B", 3, "A44", "01");
    let rx = link(&sim, "B").read().unwrap().rx;
    let text: Vec<&str> = rx.iter().map(|r| r.status.text.as_str()).collect();
    let expected = ["El emisor no está en la red", "Ese canal emisor no existe en la red", "Distinta frecuencia de muestreo o formato", "Sin conectar"];
    assert_eq!(text, expected);
    assert!(rx[..3].iter().all(|r| r.status.health == Health::Bad));
}

#[test]
fn renames_channels() {
    let sim = Sim::start(&[Spec::new("A", 2, 2)], false).unwrap();
    let mut a = link(&sim, "A");
    a.rename(Kind::Tx, 2, "Voz-1").unwrap();
    a.rename(Kind::Rx, 1, "PA-L").unwrap();
    assert!(a.rename(Kind::Tx, 1, "con espacio").is_err());
    let r = a.read().unwrap();
    assert_eq!((r.tx[1].name.as_str(), r.rx[0].name.as_str(), r.tx[0].name.as_str()), ("Voz-1", "PA-L", "01"));
}

#[test]
fn silence_is_an_error() {
    let mute = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = mute.local_addr().unwrap().port();
    assert!(Link::new(Ipv4Addr::LOCALHOST, port, "2.7.41").unwrap().read().is_err());
}

/// El camino entero: anuncio mDNS, lectura, orden y relectura.
#[test]
fn finds_them_on_the_network() {
    let sim = Sim::start(&[Spec::new("Emisor-1", 2, 0), Spec::new("Receptor-1", 0, 2)], true).unwrap();
    let net = Net::start(&Options { simulated: true, ..Default::default() }, || {}).unwrap();
    let wait = |what: &str, ok: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !ok() {
            assert!(start.elapsed() < Duration::from_secs(15), "{what}: {:?}", net.devices());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let ready = |name: &str| net.devices().iter().any(|d| d.name == name && d.online);
    wait("aparecen", &|| ready("Emisor-1") && ready("Receptor-1"));
    net.route("Receptor-1", vec![Change { rx: 2, source: from("Emisor-1", "01") }]);
    wait("conecta", &|| net.devices().iter().any(|d| d.name == "Receptor-1" && d.rx[1].status.health == Health::Good));
    assert_eq!(sim.source("Receptor-1", 2), Some(("Emisor-1".into(), "01".into())));
    // Un nombre de equipo imposible no se manda, y se dice.
    net.route("Receptor-1", vec![Change { rx: 1, source: from("Con.punto", "01") }]);
    wait("avisa", &|| net.notices().iter().any(|n| n.bad && n.text.starts_with("Receptor-1")));
    assert_eq!(sim.source("Receptor-1", 1), None);
}
