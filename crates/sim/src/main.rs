//! `patchred-sim`: una red Dante de mentira en este ordenador, para `patchred --simulado`.

use patchred_sim::{Sim, Spec};

fn main() -> anyhow::Result<()> {
    let mut slow = Spec::new("PC-Presentaciones", 2, 2);
    slow.rate = 44_100;
    let specs = [Spec::new("Mesa-FOH", 32, 32), Spec::new("Stagebox-1", 16, 8), Spec::new("Amplificadores", 0, 8), Spec::new("Grabadora", 64, 64), slow];
    let sim = Sim::start(&specs, true)?;
    for (i, name) in ["Voz-1", "Voz-2", "Guitarra", "Bajo", "Bombo", "Caja", "Aereos-L", "Aereos-R"].iter().enumerate() {
        sim.name_tx("Stagebox-1", i + 1, name);
        sim.connect("Mesa-FOH", i + 1, "Stagebox-1", name);
    }
    for (i, name) in ["PA-Izquierda", "PA-Derecha", "Sub", "Monitores"].iter().enumerate() {
        sim.name_rx("Amplificadores", i + 1, name);
    }
    sim.connect("Amplificadores", 1, "Mesa-FOH", "01");
    sim.connect("Amplificadores", 2, "Mesa-FOH", "02");
    sim.connect("Mesa-FOH", 17, "PC-Presentaciones", "01");
    sim.connect("Mesa-FOH", 18, "Stagebox-2", "01");
    for (name, port) in &sim.ports {
        println!("{name}: 127.0.0.1:{port}");
    }
    println!("Ctrl+C para apagarlos");
    loop {
        std::thread::park();
    }
}
