//! Presets: ficheros en ~/.config/patchred/presets, uno por preset.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use eframe::egui::{self, RichText, ScrollArea, Ui};
use patchred_red::idioma::tr;
use patchred_red::preset::Preset;
use patchred_red::t;

use crate::{App, theme};

#[derive(Default)]
pub struct Presets {
    name: String,
    loading: Option<(String, Preset)>,
    deleting: Option<String>,
    message: Option<(bool, String)>,
}

/// ~/.config/patchred
pub fn config() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let base = base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"))).context(tr("no hay carpeta personal", "there is no home folder"))?;
    Ok(base.join("patchred"))
}

fn folder() -> Result<PathBuf> {
    Ok(config()?.join("presets"))
}

fn file(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\0']) || name.len() > 100 {
        bail!(tr("ese nombre no vale", "that name is not valid"));
    }
    Ok(folder()?.join(format!("{name}.json")))
}

fn list() -> Vec<String> {
    let entries = folder().ok().and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries.filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".json")?.to_owned())).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

fn save(name: &str, preset: &Preset) -> Result<()> {
    let path = file(name)?;
    std::fs::create_dir_all(folder()?)?;
    // Primero aparte: si se corta a medias, el que había sigue entero.
    let half = path.with_extension("tmp");
    std::fs::write(&half, serde_json::to_vec_pretty(preset)?)?;
    Ok(std::fs::rename(half, path)?)
}

fn load(name: &str) -> Result<Preset> {
    let preset: Preset = serde_json::from_slice(&std::fs::read(file(name)?)?)?;
    if preset.version != 1 {
        bail!(tr("es de una versión más nueva de PatchRed", "it comes from a newer version of PatchRed"));
    }
    Ok(preset)
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let names = list();
    ui.label(RichText::new(tr("Un preset guarda de dónde recibe cada canal de los equipos que ahora contestan.", "A preset saves where each channel receives from, for the devices responding now.")).color(theme::MUTED));
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.presets.name).hint_text(tr("nombre del preset", "preset name")));
        let name = app.presets.name.trim().to_owned();
        let exists = names.contains(&name);
        let preset = Preset::capture(&app.devices);
        let ok = !name.is_empty() && !preset.receivers.is_empty();
        if ui.add_enabled(ok, egui::Button::new(if exists { tr("Sustituir el que hay", "Replace the existing one") } else { tr("Guardar", "Save") })).clicked() {
            app.presets.message = Some(match save(&name, &preset) {
                Ok(()) => (false, t!("Guardado «{name}», con {} equipos", "“{name}” saved. Devices: {}", preset.receivers.len())),
                Err(e) => (true, t!("No se ha guardado: {e:#}", "Not saved: {e:#}")),
            });
        }
    });
    if let Some((bad, text)) = &app.presets.message {
        ui.label(RichText::new(text).color(if *bad { theme::ERROR } else { theme::TEXT }));
    }
    ui.separator();
    if names.is_empty() {
        ui.label(tr("Todavía no hay ninguno.", "There are none yet."));
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for name in names {
            ui.horizontal(|ui| {
                if ui.button(tr("Cargar…", "Load…")).clicked() {
                    match load(&name) {
                        Ok(p) => app.presets.loading = Some((name.clone(), p)),
                        Err(e) => app.presets.message = Some((true, t!("No se puede leer «{name}»: {e:#}", "Cannot read “{name}”: {e:#}"))),
                    }
                }
                if app.presets.deleting.as_ref() == Some(&name) {
                    if ui.button(RichText::new(tr("Sí, borrar", "Yes, delete")).color(theme::ERROR)).clicked() {
                        let gone = file(&name).and_then(|f| Ok(std::fs::remove_file(f)?));
                        app.presets.message = gone.err().map(|e| (true, t!("No se ha borrado: {e:#}", "Not deleted: {e:#}")));
                        app.presets.deleting = None;
                    }
                    if ui.button("No").clicked() {
                        app.presets.deleting = None;
                    }
                } else if ui.button(tr("Borrar", "Delete")).clicked() {
                    app.presets.deleting = Some(name.clone());
                }
                ui.label(&name);
            });
        }
    });
    confirm(app, ui);
}

/// Antes de cargarlo se enseña qué cambiaría.
fn confirm(app: &mut App, ui: &mut Ui) {
    let Some((name, preset)) = app.presets.loading.take() else { return };
    let plan = preset.plan(&app.devices);
    let (mut go, mut cancel) = (false, false);
    let modal = egui::Modal::new(egui::Id::unique("cargar")).show(ui.ctx(), |ui| {
        ui.label(RichText::new(t!("Cargar «{name}»", "Load “{name}”")).size(18.0).strong());
        for (device, changes) in &plan.changes {
            let off = changes.iter().filter(|c| c.source.is_none()).count();
            ui.label(t!("{device}: {} cambios, {off} de ellos desconectan", "{device}: {} change(s), {off} disconnecting", changes.len()));
        }
        if plan.count() == 0 {
            ui.label(tr("No hay nada que cambiar en los equipos que contestan.", "There is nothing to change on the devices responding."));
        }
        if !plan.absent.is_empty() {
            ui.label(RichText::new(t!("No contestan y no se tocan: {}", "Not responding, left untouched: {}", plan.absent.join(", "))).color(theme::WARN));
        }
        if !plan.missing_sources.is_empty() {
            let text = t!("Emisores que no están ahora: {}. Se conectarán cuando aparezcan.", "Transmitters not present now: {}. They will connect when they appear.", plan.missing_sources.join(", "));
            ui.label(RichText::new(text).color(theme::WARN));
        }
        if !app.armed {
            ui.label(RichText::new(tr("Está en «SOLO VER»: cierra esto y permite los cambios.", "It is in “VIEW ONLY”: close this and allow changes.")).color(theme::WARN));
        }
        ui.horizontal(|ui| {
            go = ui.add_enabled(app.armed && plan.count() > 0, egui::Button::new(t!("Hacer {} cambios", "Apply {} change(s)", plan.count()))).clicked();
            cancel = ui.button(tr("Cancelar", "Cancel")).clicked();
        });
    });
    if go {
        for (device, changes) in plan.changes {
            app.route(&device, changes);
        }
    } else if !cancel && !modal.should_close() {
        app.presets.loading = Some((name, preset));
    }
}
