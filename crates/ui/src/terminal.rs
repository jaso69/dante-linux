//! Lo mismo sin ventana, para guiones y para mirar por ssh.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use patchred_red::{Change, Device, Health, Net, Options, Source};

use crate::Orden;

const SEARCH: Duration = Duration::from_secs(4);
const LIMIT: Duration = Duration::from_secs(10);

pub fn run(options: &Options, order: Orden) -> Result<()> {
    let net = Net::start(options, || {})?;
    match order {
        Orden::Lista => list(&net),
        Orden::Conectar { emisor, canal, receptor, numero } => {
            let sender = wait(&net, &emisor)?;
            let tx = sender.tx.iter().find(|t| t.is(&canal)).with_context(|| format!("{emisor} no tiene un canal «{canal}»"))?;
            change(&net, &receptor, numero, Some(Source { device: sender.name.clone(), channel: tx.name.clone() }))
        }
        Orden::Desconectar { receptor, numero } => change(&net, &receptor, numero, None),
    }
}

fn wait(net: &Net, name: &str) -> Result<Device> {
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        if let Some(d) = net.devices().into_iter().find(|d| d.name.eq_ignore_ascii_case(name) && d.online && d.ready) {
            return Ok(d);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    bail!("«{name}» no aparece en la red o no contesta")
}

fn list(net: &Net) -> Result<()> {
    std::thread::sleep(SEARCH);
    let devices = net.devices();
    if devices.is_empty() {
        println!("No se ha visto ningún equipo Dante");
    }
    for d in devices {
        println!("{}  {}  {} emisores, {} receptores", d.name, d.ip, d.tx.len(), d.rx.len());
        if let Some(e) = &d.error {
            println!("    {e}");
        }
        for r in &d.rx {
            if let Some(s) = &r.source {
                println!("    {:>3} {}  <-  {} · {}: {}", r.number, r.name, s.device, s.channel, r.status.text);
            }
        }
    }
    Ok(())
}

/// Lo pide y espera a verlo hecho en el equipo.
fn change(net: &Net, receiver: &str, number: u16, source: Option<Source>) -> Result<()> {
    let device = wait(net, receiver)?;
    if !device.rx.iter().any(|r| r.number == number) {
        bail!("{} no tiene el canal receptor {number}", device.name);
    }
    net.route(&device.name, vec![Change { rx: number, source: source.clone() }]);
    let start = Instant::now();
    let mut last = String::from("el equipo no lo confirma");
    while start.elapsed() < LIMIT {
        if let Some(n) = net.notices().into_iter().find(|n| n.bad) {
            bail!("{}", n.text);
        }
        let now = net.devices().into_iter().find(|d| d.name == device.name).and_then(|d| d.rx.into_iter().find(|r| r.number == number));
        if let Some(r) = now.filter(|r| r.source == source) {
            if source.is_none() || r.status.health == Health::Good {
                println!("{} · {}: {}", device.name, r.name, r.status.text);
                return Ok(());
            }
            last = r.status.text;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    bail!("{} · {number}: {last}", device.name)
}
