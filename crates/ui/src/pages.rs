//! Los equipos, uno a uno: qué son, cómo están y los nombres de sus canales.

use eframe::egui::{self, Grid, RichText, ScrollArea, Ui};
use patchred_red::idioma::tr;
use patchred_red::{Device, Kind, check_name, t};

use crate::{App, theme};

pub struct Rename {
    device: String,
    kind: Kind,
    number: u16,
    before: String,
    text: String,
}

pub fn devices(app: &mut App, ui: &mut Ui) {
    if app.devices.iter().any(|d| !d.online) && ui.button(tr("Olvidar los que ya no están", "Forget the ones that are gone")).clicked() {
        app.net.forget_absent();
    }
    let devices = std::mem::take(&mut app.devices);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for d in &devices {
            egui::Frame::new().fill(theme::CARD).corner_radius(6.0).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                device(app, ui, d);
            });
        }
    });
    ask(app, ui, &devices);
    app.devices = devices;
}

fn device(app: &mut App, ui: &mut Ui, d: &Device) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(&d.name).size(17.0).strong());
        let state = if d.online { RichText::new(tr("Contesta", "Responding")).color(theme::MUTED) } else { RichText::new(tr("Sin respuesta", "No response")).color(theme::ERROR) };
        ui.label(state);
    });
    let mut facts = vec![format!("{} {}", d.maker, d.model).trim().to_owned(), d.ip.to_string(), t!("{} emisores, {} receptores", "{} transmitters, {} receivers", d.tx.len(), d.rx.len())];
    facts.extend(d.sample_rate.map(|r| format!("{} kHz", r as f32 / 1000.0)));
    facts.extend(d.latency_ms.map(|l| t!("latencia {l} ms", "latency {l} ms")));
    facts.retain(|f| !f.is_empty());
    ui.label(RichText::new(facts.join("  ·  ")).color(theme::MUTED));
    if let Some(e) = &d.error {
        ui.label(RichText::new(e).color(theme::ERROR));
    }
    let tx = d.tx.iter().map(|t| (t.number, &t.name, true)).collect::<Vec<_>>();
    let rx = d.rx.iter().map(|r| (r.number, &r.name, r.can_rename)).collect::<Vec<_>>();
    for (title, kind, list) in [(tr("Emisores", "Transmitters"), Kind::Tx, tx), (tr("Receptores", "Receivers"), Kind::Rx, rx)] {
        if list.is_empty() {
            continue;
        }
        egui::CollapsingHeader::new(title).id_salt((&d.name, title)).show(ui, |ui| {
            Grid::new((&d.name, title, "canales")).num_columns(8).show(ui, |ui| {
                for (i, (number, name, can)) in list.into_iter().enumerate() {
                    ui.label(RichText::new(format!("{number}")).color(theme::MUTED));
                    let button = ui.add_enabled(app.armed && can && d.online, egui::Button::new(name)).on_hover_text(tr("Cambiar el nombre", "Change the name"));
                    if button.on_disabled_hover_text(tr("Para cambiar nombres, pulsa «SOLO VER»", "To change names, press “VIEW ONLY”")).clicked() {
                        app.rename = Some(Rename { device: d.name.clone(), kind, number, before: name.clone(), text: name.clone() });
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
        });
    }
}

fn ask(app: &mut App, ui: &mut Ui, devices: &[Device]) {
    let Some(mut r) = app.rename.take() else { return };
    // Las conexiones van por nombre: al cambiarlo, los que lo reciben se quedan sin él.
    let uses = |s: &patchred_red::Source, me: &str| (s.device.eq_ignore_ascii_case(&r.device) || (s.device == "." && me == r.device)) && s.channel.eq_ignore_ascii_case(&r.before);
    let listeners = if r.kind == Kind::Tx {
        devices.iter().flat_map(|d| d.rx.iter().map(move |x| (d, x))).filter(|(d, x)| x.source.as_ref().is_some_and(|s| uses(s, &d.name))).count()
    } else {
        0
    };
    let taken = devices.iter().find(|d| d.name == r.device).is_some_and(|d| match r.kind {
        Kind::Tx => d.tx.iter().any(|t| t.number != r.number && t.is(&r.text)),
        Kind::Rx => d.rx.iter().any(|x| x.number != r.number && x.name.eq_ignore_ascii_case(&r.text)),
    });
    let problem = check_name(&r.text).err().or(taken.then_some(tr("Ya hay otro canal con ese nombre", "There is already another channel with that name")));
    let (mut done, mut save) = (false, false);
    let modal = egui::Modal::new(egui::Id::unique("nombre")).show(ui.ctx(), |ui| {
        ui.label(RichText::new(t!("{}: canal {}", "{}: channel {}", r.device, r.number)).size(18.0).strong());
        let edit = ui.text_edit_singleline(&mut r.text);
        ui.label(RichText::new(problem.unwrap_or_default()).color(theme::ERROR));
        if listeners > 0 {
            let warning = t!("{listeners} receptores lo reciben por su nombre actual: puede que haya que volver a conectarlos.", "Receivers using its current name: {listeners}. They may have to be connected again.");
            ui.label(RichText::new(warning).color(theme::WARN));
        }
        let ok = problem.is_none() && r.text != r.before;
        ui.horizontal(|ui| {
            save = ui.add_enabled(ok, egui::Button::new(tr("Cambiar", "Change"))).clicked() || (ok && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            done = ui.button(tr("Cancelar", "Cancel")).clicked();
        });
    });
    if save && app.armed {
        app.net.rename(&r.device, r.kind, r.number, &r.text);
    } else if !done && !modal.should_close() {
        app.rename = Some(r);
    }
}
