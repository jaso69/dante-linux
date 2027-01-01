//! `patchred`: la matriz de conexiones de una red Dante, y lo mismo desde el terminal.

mod language;
mod matrix;
mod pages;
mod presets;
mod terminal;
mod theme;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use eframe::egui::{self, Align, Color32, Layout, RichText, Ui};
use patchred_red::idioma::{self, tr};
use patchred_red::{Change, Device, Net, Options, Source, t};

/// PatchRed: conexiones de audio Dante. Sin nada más, abre la ventana.
#[derive(Parser)]
#[command(name = "patchred", version)]
struct Cli {
    /// Busca solo por esta tarjeta de red (nombre o IP)
    #[arg(long, alias = "interface", global = true, value_name = "TARJETA")]
    interfaz: Option<String>,
    /// Solo los equipos de mentira de `patchred-sim`, en este ordenador
    #[arg(long, alias = "simulated", global = true)]
    simulado: bool,
    #[command(subcommand)]
    orden: Option<Orden>,
}

#[derive(Subcommand)]
enum Orden {
    /// Enseña los equipos y sus conexiones
    #[command(visible_alias = "list")]
    Lista,
    /// Conecta un canal emisor a un canal receptor
    #[command(visible_alias = "connect")]
    Conectar { emisor: String, canal: String, receptor: String, numero: u16 },
    /// Desconecta un canal receptor
    #[command(visible_alias = "disconnect")]
    Desconectar { receptor: String, numero: u16 },
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Matrix,
    Devices,
    Presets,
}

pub struct App {
    net: Net,
    devices: Vec<Device>,
    page: Page,
    /// Se puede cambiar algo. Al abrir, no: un clic sin querer corta un acto.
    armed: bool,
    matrix: matrix::Matrix,
    presets: presets::Presets,
    rename: Option<pages::Rename>,
    /// Lo pedido que aún no se ve en el equipo.
    pending: HashMap<(String, u16), (Option<Source>, Instant)>,
    notice: Option<(patchred_red::Notice, Instant)>,
    #[cfg(debug_assertions)]
    shot: Option<(std::path::PathBuf, Instant)>,
}

fn main() -> anyhow::Result<()> {
    idioma::set_english(language::load());
    let cli = Cli::from_arg_matches(&language::command(Cli::command()).get_matches())?;
    let options = Options { interface: cli.interfaz, simulated: cli.simulado };
    if let Some(order) = cli.orden {
        return terminal::run(&options, order);
    }
    let window = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("PatchRed").with_app_id("patchred").with_inner_size([1280.0, 860.0]).with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "patchred",
        window,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            Ok(Box::new(App::new(Net::start(&options, move || ctx.request_repaint())?)))
        }),
    )
    .map_err(|e| anyhow::anyhow!(t!("no se puede abrir la ventana: {e}", "cannot open the window: {e}")))
}

impl App {
    fn new(net: Net) -> App {
        App {
            net,
            devices: Vec::new(),
            page: Page::Matrix,
            armed: false,
            matrix: Default::default(),
            presets: Default::default(),
            rename: None,
            pending: HashMap::new(),
            notice: None,
            #[cfg(debug_assertions)]
            shot: std::env::var_os("PATCHRED_CAPTURA").map(|p| (p.into(), Instant::now())),
        }
    }

    fn route(&mut self, receiver: &str, changes: Vec<Change>) {
        if !self.armed || changes.is_empty() {
            return;
        }
        for c in &changes {
            self.pending.insert((receiver.to_owned(), c.rx), (c.source.clone(), Instant::now()));
        }
        self.net.route(receiver, changes);
    }

    fn poll(&mut self) {
        self.devices = self.net.devices();
        if let Some(n) = self.net.notices().pop() {
            self.notice = Some((n, Instant::now()));
        }
        if self.notice.as_ref().is_some_and(|(n, t)| t.elapsed() > Duration::from_secs(if n.bad { 15 } else { 5 })) {
            self.notice = None;
        }
        let devices = &self.devices;
        self.pending.retain(|(name, rx), (source, since)| {
            let now = devices.iter().find(|d| d.name == *name).and_then(|d| d.rx.iter().find(|r| r.number == *rx));
            since.elapsed() < Duration::from_secs(5) && now.is_some_and(|r| r.source != *source)
        });
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("PatchRed").size(20.0).strong());
            ui.add_space(12.0);
            for (page, name) in [(Page::Matrix, tr("Matriz", "Matrix")), (Page::Devices, tr("Equipos", "Devices")), (Page::Presets, "Presets")] {
                ui.selectable_value(&mut self.page, page, name);
            }
            ui.add_space(12.0);
            // El nombre del otro idioma, escrito en ese idioma: lo entiende quien lo busca.
            if ui.add(egui::Button::new(RichText::new(tr("English", "Español")).color(theme::MUTED)).frame(false)).clicked() {
                language::choose(!idioma::english());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (text, fill) = if self.armed { (tr("CAMBIOS PERMITIDOS", "CHANGES ALLOWED"), theme::RED) } else { (tr("SOLO VER", "VIEW ONLY"), theme::KEY) };
                let button = egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(fill);
                if ui.add(button).on_hover_text(tr("Un clic permite o impide cambiar conexiones y nombres", "One click allows or prevents changing connections and names")).clicked() {
                    self.armed = !self.armed;
                }
                let here = self.devices.iter().filter(|d| d.online).count();
                let bad = self.devices.iter().flat_map(|d| &d.rx).filter(|r| r.status.health == patchred_red::Health::Bad).count();
                if bad > 0 {
                    ui.label(RichText::new(t!("{bad} con fallo", "{bad} failed")).color(theme::ERROR));
                }
                ui.label(RichText::new(t!("{here} de {} equipos contestan", "{here} of {} devices responding", self.devices.len())).color(theme::MUTED));
            });
        });
        if let Some((n, _)) = &self.notice {
            ui.label(RichText::new(&n.text).color(if n.bad { theme::ERROR } else { theme::TEXT }));
        }
        ui.separator();
    }

    #[cfg(debug_assertions)]
    fn capture(&mut self, ctx: &egui::Context) {
        let Some((path, since)) = &self.shot else { return };
        self.matrix.open_all(&self.devices);
        self.matrix.search("stagebox", "mesa");
        if let Ok(page) = std::env::var("PATCHRED_PAGINA") {
            self.page = if page == "equipos" { Page::Devices } else { Page::Presets };
        }
        ctx.request_repaint_after(Duration::from_millis(100));
        if since.elapsed() > Duration::from_secs(4) {
            let path = path.clone();
            self.shot = None;
            let done = egui::ScreenshotCallback::new(move |image| {
                let mut out = format!("P6 {} {} 255\n", image.width(), image.height()).into_bytes();
                out.extend(image.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]));
                let _ = std::fs::write(path, out);
                std::process::exit(0);
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(done));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl App {
    fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll();
        #[cfg(debug_assertions)]
        self.capture(&ctx);
        ctx.request_repaint_after(Duration::from_millis(500));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG).inner_margin(12.0)).show(ui, |ui| {
            self.header(ui);
            match self.page {
                Page::Presets => presets::page(self, ui),
                _ if self.devices.is_empty() => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.35);
                        ui.label(RichText::new(tr("Buscando equipos Dante…", "Looking for Dante devices…")).size(20.0));
                        let hint = tr("Este ordenador tiene que estar en la misma red que ellos. Si tiene varias tarjetas, se elige con --interfaz.", "This computer has to be on the same network as them. If it has several network cards, choose one with --interface.");
                        ui.label(RichText::new(hint).color(theme::MUTED));
                    });
                }
                Page::Matrix => matrix::page(self, ui),
                Page::Devices => pages::devices(self, ui),
            }
        });
    }
}
