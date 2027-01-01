//! La matriz: emisores en columnas, receptores en filas. Solo se pinta lo que se ve, así que
//! da igual que haya miles de canales.

use std::collections::HashSet;

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, epaint::TextShape};
use patchred_red::idioma::tr;
use patchred_red::{Change, Device, Health, Source, t};

use crate::{App, theme};

const CELL: f32 = 24.0;
const LEFT: f32 = 230.0;
const TOP: f32 = 170.0;

#[derive(Default)]
pub struct Matrix {
    open_tx: HashSet<String>,
    open_rx: HashSet<String>,
    filter_tx: String,
    filter_rx: String,
    /// Emisor y receptor que se van a conectar canal a canal.
    pair: Option<(String, String)>,
    /// Dónde ha quedado la cuadrícula.
    #[cfg(test)]
    body: Option<Rect>,
}

impl Matrix {
    #[cfg(debug_assertions)]
    pub fn search(&mut self, tx: &str, rx: &str) {
        (self.filter_tx, self.filter_rx) = (tx.into(), rx.into());
    }

    pub fn open_all(&mut self, devices: &[Device]) {
        self.open_tx = devices.iter().map(|d| d.name.clone()).collect();
        self.open_rx = self.open_tx.clone();
    }
}

/// Un equipo (`channel: None`) o uno de sus canales, por posición.
#[derive(Clone, Copy, PartialEq)]
struct Line {
    device: usize,
    channel: Option<usize>,
}

/// De dónde viene un receptor, si el emisor está a la vista.
struct Wire {
    device: usize,
    channel: Option<usize>,
    health: Health,
}

fn lines<'a>(devices: &'a [Device], open: &HashSet<String>, filter: &str, channels: impl Fn(&'a Device) -> Vec<&'a str>) -> Vec<Line> {
    let filter = filter.trim().to_lowercase();
    let mut out = Vec::new();
    for (device, d) in devices.iter().enumerate() {
        let names = channels(d);
        if names.is_empty() {
            continue;
        }
        let whole = d.name.to_lowercase().contains(&filter);
        let hits: Vec<usize> = (0..names.len()).filter(|i| whole || names[*i].to_lowercase().contains(&filter)).collect();
        if hits.is_empty() {
            continue;
        }
        out.push(Line { device, channel: None });
        // Si lo que se busca es un canal, se enseña sin tener que abrir el equipo.
        if open.contains(&d.name) || !whole {
            out.extend(hits.into_iter().map(|c| Line { device, channel: Some(c) }));
        }
    }
    out
}

fn wires(devices: &[Device]) -> Vec<Vec<Option<Wire>>> {
    let find = |me: usize, s: &Source, health| {
        let device = if s.device == "." { me } else { devices.iter().position(|d| d.name.eq_ignore_ascii_case(&s.device))? };
        Some(Wire { device, channel: devices[device].tx.iter().position(|t| t.is(&s.channel)), health })
    };
    devices.iter().enumerate().map(|(me, d)| d.rx.iter().map(|r| find(me, r.source.as_ref()?, r.status.health)).collect()).collect()
}

fn colour(health: Health) -> Color32 {
    match health {
        Health::Good => Color32::from_rgb(52, 199, 100),
        Health::Working => theme::WARN,
        Health::Bad => theme::ERROR,
        Health::Idle => theme::MUTED,
    }
}

fn range(from: f32, to: f32, count: usize) -> std::ops::Range<usize> {
    ((from / CELL).max(0.0) as usize).min(count)..((to / CELL).ceil().max(0.0) as usize).min(count)
}

fn toggle(set: &mut HashSet<String>, name: &str) {
    if !set.remove(name) {
        set.insert(name.to_owned());
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(tr("Receptores", "Receivers"));
        ui.add(egui::TextEdit::singleline(&mut app.matrix.filter_rx).hint_text(tr("buscar", "search")).desired_width(150.0));
        ui.add_space(12.0);
        ui.label(tr("Emisores", "Transmitters"));
        ui.add(egui::TextEdit::singleline(&mut app.matrix.filter_tx).hint_text(tr("buscar", "search")).desired_width(150.0));
        ui.add_space(12.0);
        if ui.button(tr("Abrir todo", "Open all")).clicked() {
            app.matrix.open_all(&app.devices);
        }
        if ui.button(tr("Cerrar todo", "Close all")).clicked() {
            app.matrix.open_tx.clear();
            app.matrix.open_rx.clear();
        }
    });
    let devices = std::mem::take(&mut app.devices);
    grid(app, ui, &devices);
    pair(app, ui, &devices);
    app.devices = devices;
}

fn grid(app: &mut App, ui: &mut Ui, devices: &[Device]) {
    let cols = lines(devices, &app.matrix.open_tx, &app.matrix.filter_tx, |d| d.tx.iter().map(|t| t.name.as_str()).collect());
    let rows = lines(devices, &app.matrix.open_rx, &app.matrix.filter_rx, |d| d.rx.iter().map(|r| r.name.as_str()).collect());
    let wires = wires(devices);

    let size = Vec2::new(ui.available_width(), (ui.available_height() - 30.0).max(TOP + CELL * 4.0));
    let (all, _) = ui.allocate_exact_size(size, Sense::hover());
    let body = Rect::from_min_max(all.min + Vec2::new(LEFT, TOP), all.max);
    #[cfg(test)]
    {
        app.matrix.body = Some(body);
    }
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body));
    inner.set_clip_rect(body.intersect(ui.clip_rect()));
    let mut hover: Option<(usize, usize)> = None;
    let mut clicked = false;
    let output = ScrollArea::both().auto_shrink(false).show_viewport(&mut inner, |ui, view| {
        let total = Vec2::new(cols.len() as f32, rows.len() as f32) * CELL;
        let (area, response) = ui.allocate_exact_size(total, Sense::click());
        let at = response.hover_pos().map(|p| (p - area.min) / CELL);
        hover = at.map(|v| (v.y as usize, v.x as usize)).filter(|(r, c)| *r < rows.len() && *c < cols.len());
        clicked = response.clicked();
        let painter = ui.painter();
        for r in range(view.top(), view.bottom(), rows.len()) {
            for c in range(view.left(), view.right(), cols.len()) {
                let cell = Rect::from_min_size(area.min + Vec2::new(c as f32, r as f32) * CELL, Vec2::splat(CELL));
                let crossed = hover.is_some_and(|(hr, hc)| hr == r || hc == c);
                paint(app, painter, cell, devices, &wires, rows[r], cols[c], crossed);
            }
        }
    });
    let offset = output.state.clamped_offset();
    headers(app, ui, all, offset, devices, &rows, &cols, hover);

    let info = hover.map(|(r, c)| describe(devices, rows[r], cols[c]));
    let hint = if app.armed { tr("Un clic conecta o desconecta. En el cruce de dos equipos, conecta canal a canal.", "One click connects or disconnects. Where two devices cross, it connects channel by channel.") } else { tr("Para cambiar algo, pulsa «SOLO VER».", "To change anything, press “VIEW ONLY”.") };
    ui.label(info.map_or_else(|| RichText::new(hint).color(theme::MUTED), RichText::new));

    if let (true, true, Some((r, c))) = (clicked, app.armed, hover) {
        let (row, col) = (rows[r], cols[c]);
        let (receiver, sender) = (&devices[row.device], &devices[col.device]);
        match (row.channel, col.channel) {
            (Some(rx), Some(tx)) => {
                let on = matches!(&wires[row.device][rx], Some(w) if w.device == col.device && w.channel == Some(tx));
                let source = (!on).then(|| Source { device: sender.name.clone(), channel: sender.tx[tx].name.clone() });
                app.route(&receiver.name, vec![Change { rx: receiver.rx[rx].number, source }]);
            }
            (None, None) => app.matrix.pair = Some((sender.name.clone(), receiver.name.clone())),
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint(app: &App, painter: &Painter, cell: Rect, devices: &[Device], wires: &[Vec<Option<Wire>>], row: Line, col: Line, crossed: bool) {
    let title = row.channel.is_none() || col.channel.is_none();
    let fill = match (title, crossed) {
        (true, true) => theme::KEY,
        (true, false) => theme::CARD,
        (false, true) => theme::CARD,
        (false, false) => theme::BG,
    };
    painter.rect(cell, 0.0, fill, Stroke::new(0.5, theme::LINE), StrokeKind::Inside);
    let receiver = &devices[row.device];
    let hits = |w: &&Wire| w.device == col.device && (col.channel.is_none() || w.channel == col.channel);
    let Some(rx) = row.channel else {
        let found: Vec<Health> = wires[row.device].iter().flatten().filter(hits).map(|w| w.health).collect();
        if !found.is_empty() {
            let worst = [Health::Bad, Health::Working].into_iter().find(|h| found.contains(h)).unwrap_or(Health::Good);
            painter.text(cell.center(), Align2::CENTER_CENTER, found.len(), FontId::proportional(12.0), colour(worst));
        }
        return;
    };
    if let Some(w) = wires[row.device][rx].as_ref().filter(hits) {
        // Con el receptor sin contestar, lo que se pinta es lo último que se supo.
        let tint = if receiver.online { colour(w.health) } else { theme::MUTED };
        if title {
            painter.circle_filled(cell.center(), 3.5, tint);
        } else if w.health == Health::Bad {
            // También por la forma: no todo el mundo distingue el rojo del verde.
            painter.rect_filled(cell.shrink(5.0), 2.0, tint);
            painter.text(cell.center(), Align2::CENTER_CENTER, "!", FontId::proportional(14.0), theme::BG);
        } else {
            painter.circle_filled(cell.center(), 7.0, tint);
        }
    }
    let Some(tx) = col.channel else { return };
    if let Some((wanted, _)) = app.pending.get(&(receiver.name.clone(), receiver.rx[rx].number)) {
        let sender = &devices[col.device];
        if wanted.as_ref().is_some_and(|s| s.device == sender.name && sender.tx[tx].is(&s.channel)) {
            painter.circle_stroke(cell.center(), 7.0, Stroke::new(2.0, theme::WARN));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn headers(app: &mut App, ui: &mut Ui, all: Rect, offset: Vec2, devices: &[Device], rows: &[Line], cols: &[Line], hover: Option<(usize, usize)>) {
    let left = Rect::from_min_max(Pos2::new(all.left(), all.top() + TOP), Pos2::new(all.left() + LEFT, all.bottom()));
    let top = Rect::from_min_max(Pos2::new(all.left() + LEFT, all.top()), Pos2::new(all.right(), all.top() + TOP));
    let font = FontId::proportional(13.0);
    let look = |line: Line, lit: bool, dead: bool| {
        let fill = if lit { theme::KEY } else if line.channel.is_none() { theme::CARD } else { theme::BG };
        (fill, if dead { theme::MUTED } else { theme::TEXT })
    };
    let arrow = |open: bool| if open { "–" } else { "+" };

    let painter = ui.painter_at(left);
    for r in range(offset.y, offset.y + left.height(), rows.len()) {
        let line = rows[r];
        let d = &devices[line.device];
        let rect = Rect::from_min_size(Pos2::new(left.left(), left.top() + r as f32 * CELL - offset.y), Vec2::new(LEFT, CELL));
        let (fill, text) = look(line, hover.is_some_and(|h| h.0 == r), !d.online);
        painter.rect(rect, 0.0, fill, Stroke::new(0.5, theme::LINE), StrokeKind::Inside);
        let (label, indent) = match line.channel {
            None => (format!("{} {}", arrow(app.matrix.open_rx.contains(&d.name)), d.name), 6.0),
            Some(c) => (d.rx[c].name.clone(), 26.0),
        };
        painter.with_clip_rect(rect.intersect(left).with_max_x(rect.right() - 20.0)).text(rect.left_center() + Vec2::new(indent, 0.0), Align2::LEFT_CENTER, label, font.clone(), text);
        // Un fallo se ve aquí aunque el emisor no salga en la matriz.
        let health = match line.channel {
            Some(c) => d.rx[c].status.health,
            None if d.rx.iter().any(|x| x.status.health == Health::Bad) => Health::Bad,
            None => Health::Idle,
        };
        if health != Health::Idle {
            painter.circle_filled(rect.right_center() - Vec2::new(11.0, 0.0), 4.0, if d.online { colour(health) } else { theme::MUTED });
        }
        let seen = rect.intersect(left);
        if line.channel.is_none() && seen.is_positive() && ui.interact(seen, ui.scope_id().with(("rx", line.device)), Sense::click()).clicked() {
            toggle(&mut app.matrix.open_rx, &d.name);
        }
    }

    let painter = ui.painter_at(top);
    for c in range(offset.x, offset.x + top.width(), cols.len()) {
        let line = cols[c];
        let d = &devices[line.device];
        let rect = Rect::from_min_size(Pos2::new(top.left() + c as f32 * CELL - offset.x, top.top()), Vec2::new(CELL, TOP));
        let (fill, text) = look(line, hover.is_some_and(|h| h.1 == c), !d.online);
        painter.rect(rect, 0.0, fill, Stroke::new(0.5, theme::LINE), StrokeKind::Inside);
        let (label, indent) = match line.channel {
            None => (format!("{} {}", arrow(app.matrix.open_tx.contains(&d.name)), d.name), 6.0),
            Some(i) => (d.tx[i].name.clone(), 26.0),
        };
        let galley = painter.layout_no_wrap(label, font.clone(), text);
        let at = Pos2::new(rect.center().x - galley.size().y / 2.0, rect.bottom() - indent);
        painter.with_clip_rect(rect.intersect(top)).add(TextShape::new(at, galley, text).with_angle(-std::f32::consts::FRAC_PI_2));
        let seen = rect.intersect(top);
        if line.channel.is_none() && seen.is_positive() && ui.interact(seen, ui.scope_id().with(("tx", line.device)), Sense::click()).clicked() {
            toggle(&mut app.matrix.open_tx, &d.name);
        }
    }
    let corner = ui.painter();
    let at = all.min + Vec2::new(LEFT, TOP);
    corner.text(at - Vec2::new(10.0, TOP - 14.0), Align2::RIGHT_CENTER, tr("Emisores", "Transmitters"), font.clone(), theme::MUTED);
    corner.text(at - Vec2::new(LEFT - 6.0, 14.0), Align2::LEFT_CENTER, tr("Receptores", "Receivers"), font, theme::MUTED);
}

fn describe(devices: &[Device], row: Line, col: Line) -> String {
    let (receiver, sender) = (&devices[row.device], &devices[col.device]);
    let tx = col.channel.map(|c| format!(" · {}", sender.tx[c].name)).unwrap_or_default();
    let mut text = format!("{}{tx}  »  {}", sender.name, receiver.name);
    if let Some(rx) = row.channel.map(|c| &receiver.rx[c]) {
        text += &format!(" · {}", rx.name);
        text += &match &rx.source {
            Some(s) => t!("      Ahora recibe {} · {}: {}", "      Now receiving {} · {}: {}", s.device, s.channel, rx.status.text),
            None => tr("      Ahora no recibe nada", "      Now receiving nothing").to_owned(),
        };
    }
    text
}

/// Canal a canal: el 1 con el 1, el 2 con el 2…
fn straight(sender: &Device, receiver: &Device) -> Vec<Change> {
    let source = |i: usize| Some(Source { device: sender.name.clone(), channel: sender.tx[i].name.clone() });
    (0..sender.tx.len().min(receiver.rx.len())).map(|i| Change { rx: receiver.rx[i].number, source: source(i) }).collect()
}

fn pair(app: &mut App, ui: &mut Ui, devices: &[Device]) {
    let Some((from, to)) = app.matrix.pair.clone() else { return };
    let find = |name: &str| devices.iter().find(|d| d.name == name);
    let (Some(sender), Some(receiver)) = (find(&from), find(&to)) else {
        app.matrix.pair = None;
        return;
    };
    let connect = straight(sender, receiver);
    let same = |r: &&patchred_red::Rx| r.source.as_ref().is_some_and(|s| s.device.eq_ignore_ascii_case(&from) || (s.device == "." && from == to));
    let clear: Vec<Change> = receiver.rx.iter().filter(same).map(|r| Change { rx: r.number, source: None }).collect();
    let busy = receiver.rx[..connect.len()].iter().zip(&connect).filter(|(r, c)| r.source.is_some() && r.source != c.source).count();
    let mut chosen = None;
    let modal = egui::Modal::new(egui::Id::unique("pareja")).show(ui.ctx(), |ui| {
        ui.label(RichText::new(format!("{from}  »  {to}")).size(18.0).strong());
        ui.label(t!("Conectar canal a canal cambia los {} primeros receptores.", "Connecting channel by channel changes the first {} receivers.", connect.len()));
        if busy > 0 {
            ui.label(RichText::new(t!("{busy} reciben ahora otra cosa y la perderán.", "Receivers that will lose what they get now: {busy}.")).color(theme::WARN));
        }
        ui.horizontal(|ui| {
            if ui.button(t!("Conectar {}", "Connect {}", connect.len())).clicked() {
                chosen = Some(Some(connect.clone()));
            }
            if ui.add_enabled(!clear.is_empty(), egui::Button::new(t!("Desconectar {}", "Disconnect {}", clear.len()))).clicked() {
                chosen = Some(Some(clear.clone()));
            }
            if ui.button(tr("Cancelar", "Cancel")).clicked() {
                chosen = Some(None);
            }
        });
    });
    if let Some(changes) = chosen {
        app.matrix.pair = None;
        app.route(&to, changes.unwrap_or_default());
    } else if modal.should_close() {
        app.matrix.pair = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use patchred_red::{Net, Options};
    use patchred_sim::{Sim, Spec};

    use super::*;

    /// Clics de verdad sobre la cuadrícula, sin ventana, hasta el equipo (simulado).
    #[test]
    fn clicks_connect_only_when_allowed() {
        let sim = Sim::start(&[Spec::new("Clic-A", 2, 0), Spec::new("Clic-B", 0, 2)], true).unwrap();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut app = App::new(Net::start(&Options { simulated: true, ..Default::default() }, || {}).unwrap());
        let frame = |app: &mut App, events: Vec<egui::Event>| {
            let screen = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0)));
            ctx.run_ui(egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| app.frame(ui)).textures_delta.clear();
        };
        let until = |app: &mut App, what: &str, ok: &dyn Fn(&App) -> bool| {
            let start = Instant::now();
            loop {
                frame(app, vec![]);
                if ok(app) {
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(15), "{what}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        until(&mut app, "aparecen", &|a| ["Clic-A", "Clic-B"].iter().all(|n| a.devices.iter().any(|d| d.name == *n && d.online)));
        // Con las otras pruebas a la vez puede haber más equipos: solo estos dos.
        app.matrix.filter_tx = "clic-a".into();
        app.matrix.filter_rx = "clic-b".into();
        let all = app.net.devices();
        app.matrix.open_all(&all);
        until(&mut app, "se pinta", &|a| a.matrix.body.is_some());

        // Fila del receptor 1, columna del emisor 2 (la 0 de cada lado es el equipo).
        let at = app.matrix.body.unwrap().min + Vec2::new(2.5, 1.5) * CELL;
        let click = |app: &mut App| {
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            for events in [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![]] {
                frame(app, events);
            }
        };
        click(&mut app);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(sim.source("Clic-B", 1), None, "en «solo ver» no se toca nada");
        app.armed = true;
        let source = |a: &App| a.devices.iter().find(|d| d.name == "Clic-B").and_then(|d| d.rx[0].source.clone());
        click(&mut app);
        until(&mut app, "conecta", &|a| source(a).is_some_and(|s| s.device == "Clic-A" && s.channel == "02"));
        assert_eq!(sim.source("Clic-B", 2), None);
        click(&mut app);
        until(&mut app, "desconecta", &|a| source(a).is_none());
        assert_eq!(sim.source("Clic-B", 1), None);
    }
}
