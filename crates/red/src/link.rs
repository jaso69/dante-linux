//! La conversación con un equipo. Los mensajes los hace y los lee `netaudio-core`, que
//! conoce tanto los equipos antiguos como los modernos (ARC 2.8.9 en adelante).

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use netaudio_core::channel_inventory::ChannelInventory;
use netaudio_core::client::Client;
use netaudio_core::inventory::InventoryState;
use netaudio_core::parser::{parse_channel_audio_metadata, parse_tx_friendly_page};
use netaudio_core::protocol::{self, ArcProtocol};
use netaudio_core::responses::{parse_channel_name_protocol, parse_command_acknowledgement};
use netaudio_core::spec::plan_subscription_command_groups;
use serde_json::{Value, json};

use crate::idioma::tr;
use crate::model::{Change, Kind, Rx, Source, Status, Tx};
use crate::t;

const TIMEOUT: Duration = Duration::from_millis(400);
const ATTEMPTS: u32 = 3;
const AUDIO: u64 = 3;
const PAGES: usize = 64;

pub struct Link {
    client: Client,
    port: u16,
    protocol: ArcProtocol,
    next: u16,
}

#[derive(Debug)]
pub struct Reading {
    pub rx: Vec<Rx>,
    pub tx: Vec<Tx>,
    pub sample_rate: Option<u32>,
}

impl Link {
    pub fn new(ip: Ipv4Addr, port: u16, version: &str) -> Result<Link> {
        let local = ip.is_loopback().then_some(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let client = Client::new(IpAddr::V4(ip), local, port, TIMEOUT, ATTEMPTS).map_err(|e| anyhow!("{e}"))?;
        let protocol = protocol::arc_protocol(Some(version), false).map_err(|e| anyhow!(e))?.context(tr("sin versión de protocolo", "no protocol version"))?;
        Ok(Link { client, port, protocol, next: 0 })
    }

    fn ask(&mut self, command: &Value) -> Result<Vec<u8>> {
        let ready = self.client.prepare_command(&command.to_string()).map_err(|e| anyhow!("{e}"))?;
        self.client.request_prepared(&ready).map_err(|e| anyhow!("{e}"))
    }

    fn order(&mut self, command: &Value) -> Result<()> {
        let reply = self.ask(command)?;
        let ack = parse_command_acknowledgement(&reply).context(tr("respuesta que no se entiende", "reply not understood"))?;
        if !ack.accepted {
            bail!(t!("el equipo lo ha rechazado (0x{:04x})", "the device rejected it (0x{:04x})", ack.result_code));
        }
        Ok(())
    }

    pub fn read(&mut self) -> Result<Reading> {
        if self.protocol.modern_channel_inventory { self.read_modern() } else { self.read_classic() }
    }

    fn read_classic(&mut self) -> Result<Reading> {
        let count = self.client.get_channel_count().map_err(|e| anyhow!("{e}"))?;
        let (mut rx, mut sample_rate) = (Vec::new(), None);
        if count.rx_count > 0 {
            (rx, sample_rate) = self.receivers(count.rx_count)?;
        }
        let mut tx = Vec::new();
        if count.tx_count > 0 {
            let names = self.friendly_names(count.tx_count)?;
            for c in self.client.get_tx_channels().map_err(|e| anyhow!(t!("emisores: {e}", "transmitters: {e}")))? {
                let factory = c.name.unwrap_or_else(|| format!("{:02}", c.number));
                let friendly = names.iter().find(|(n, name)| *n == c.number && !name.is_empty());
                tx.push(Tx { number: c.number, name: friendly.map_or_else(|| factory.clone(), |(_, n)| n.clone()), factory });
            }
        }
        Ok(Reading { rx, tx, sample_rate })
    }

    /// Pide una lista de canales desde `from`. Con numeración aparte de la de `Client`, para no
    /// confundir respuestas atrasadas.
    fn list(&mut self, opcode: u16, from: u16, to: u16) -> Result<Vec<u8>> {
        self.next = (self.next + 1) % 0x4000;
        let words = [protocol::PROTOCOL_ID, 16, 0x8000 | self.next, opcode, 0, 1, from, to];
        let packet: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
        self.client.request_raw(&packet, self.port).map_err(|e| anyhow!("{e}"))
    }

    /// `Client` rechaza las páginas de más de 16 receptores, y no todos los equipos las hacen así.
    fn receivers(&mut self, count: u16) -> Result<(Vec<Rx>, Option<u32>)> {
        let (mut all, mut sample_rate) = (Vec::<Rx>::new(), None);
        while all.len() < usize::from(count) {
            let from = all.len() as u16 + 1;
            let reply = self.list(protocol::OPCODE_RX_CHANNELS, from, 0).context(tr("receptores", "receivers"))?;
            sample_rate = sample_rate.or_else(|| parse_channel_audio_metadata(&reply).map(|m| m.sample_rate));
            let page = receiver_page(&reply, from).with_context(|| t!("receptores desde el {from}: respuesta que no se entiende", "receivers from {from}: reply not understood"))?;
            if page.is_empty() {
                bail!(t!("dice tener {count} receptores y solo enseña {}", "it reports {count} receivers but only shows {}", all.len()));
            }
            all.extend(page);
        }
        all.truncate(count.into());
        Ok((all, sample_rate))
    }

    /// `Client` solo pide la primera página: en equipos grandes faltarían nombres.
    fn friendly_names(&mut self, count: u16) -> Result<Vec<(u16, String)>> {
        let mut names: Vec<(u16, String)> = Vec::new();
        let mut from = 1u16;
        while from <= count {
            let reply = self.list(protocol::OPCODE_TX_CHANNEL_NAMES, from, count).context(tr("nombres", "names"))?;
            let page = parse_tx_friendly_page(&reply, from).context(tr("nombres de emisores que no se entienden", "transmitter names not understood"))?;
            let Some(last) = page.last().map(|(n, _)| *n) else { break };
            names.extend(page);
            from = last.saturating_add(1);
        }
        Ok(names)
    }

    fn inventory(&mut self, kind: &str) -> Result<Vec<Value>> {
        let mut inventory = ChannelInventory::new(kind, self.protocol.protocol_id, PAGES).map_err(|e| anyhow!(e))?;
        loop {
            match inventory.state() {
                InventoryState::Pending { next_command, .. } => {
                    let reply = self.ask(&Value::Object(next_command))?;
                    inventory.accept(&reply).map_err(|e| anyhow!(e))?;
                }
                InventoryState::Complete { inventory, .. } => {
                    let records = inventory.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
                    return Ok(records.into_iter().filter(|r| r["media_type_code"].as_u64() == Some(AUDIO)).collect());
                }
                InventoryState::Partial { .. } => bail!(tr("lista de canales a medias", "incomplete channel list")),
            }
        }
    }

    fn read_modern(&mut self) -> Result<Reading> {
        let text = |r: &Value, key: &str| r[key].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let word = |r: &Value, key: &str| r[key].as_u64().and_then(|n| u16::try_from(n).ok());
        let mut sample_rate = None;
        let mut rx = Vec::new();
        for r in self.inventory("rx")? {
            let number = word(&r, "channel_number").context(tr("receptor sin número", "receiver without a number"))?;
            sample_rate = sample_rate.or(r["sample_rate"].as_u64().map(|n| n as u32));
            rx.push(Rx {
                number,
                name: text(&r, "local_channel_name").unwrap_or_else(|| format!("{number:02}")),
                source: source(text(&r, "source_device_name"), text(&r, "source_channel_name")),
                status: Status::decode(word(&r, "subscription_status_code").unwrap_or(0xffff), word(&r, "receiver_status_code").unwrap_or(0)),
                media: word(&r, "media_type_code"),
                can_rename: r["can_rename"].as_bool().unwrap_or(false),
            });
        }
        let mut tx = Vec::new();
        for r in self.inventory("tx")? {
            let number = word(&r, "channel_number").context(tr("emisor sin número", "transmitter without a number"))?;
            sample_rate = sample_rate.or(r["sample_rate"].as_u64().map(|n| n as u32));
            let name = text(&r, "channel_name").unwrap_or_else(|| format!("{number:02}"));
            // Pese a su nombre, «friendly» es aquí el de fábrica (así lo trata netaudio).
            tx.push(Tx { number, factory: text(&r, "friendly_channel_name").unwrap_or_else(|| name.clone()), name });
        }
        Ok(Reading { rx, tx, sample_rate })
    }

    /// Latencia, en ms. No todos los equipos la dicen.
    pub fn latency(&mut self) -> Option<f32> {
        let s = self.client.get_device_settings().ok()?;
        s.active_latency_ns.or(s.configured_latency_ns).map(|ns| ns as f32 / 1e6)
    }

    pub fn route(&mut self, receivers: &[Rx], changes: &[Change]) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let records: Vec<Value> = changes
            .iter()
            .map(|c| match &c.source {
                Some(s) => json!({"action": "set", "rx_channel": c.rx, "tx_channel": s.channel, "tx_device": s.device}),
                None => json!({"action": "clear", "rx_channel": c.rx}),
            })
            .collect();
        let plan = json!({
            "protocol_id": self.protocol.protocol_id,
            "channels": receivers.iter().map(|r| json!({"number": r.number, "media_type_code": r.media})).collect::<Vec<_>>(),
            "records": records,
        });
        let groups = plan_subscription_command_groups(&plan.to_string()).map_err(|e| anyhow!("{e}"))?;
        let total = groups.len();
        for (done, group) in groups.into_iter().enumerate() {
            self.order(&group.command).with_context(|| t!("hechos {done} de {total} grupos de cambios", "{done} of {total} groups of changes done"))?;
        }
        Ok(())
    }

    pub fn rename(&mut self, kind: Kind, number: u16, name: &str) -> Result<()> {
        check_name(name).map_err(|e| anyhow!(e))?;
        let kind_name = if kind == Kind::Rx { "rx" } else { "tx" };
        // El equipo dice con cuál de los dos protocolos quiere los nombres.
        let probe = ChannelInventory::new(kind_name, self.protocol.channel_name_probe_protocol_id, 1).map_err(|e| anyhow!(e))?;
        let InventoryState::Pending { next_command, .. } = probe.state() else { bail!(tr("sin consulta inicial", "no initial query")) };
        let reply = self.ask(&Value::Object(next_command))?;
        let protocol = parse_channel_name_protocol(&reply, kind == Kind::Rx).context(tr("el equipo no dice cómo cambiar nombres", "the device does not say how to change names"))?;
        self.order(&json!({
            "command": "set_channel_name", "channel_type": kind_name, "channel_number": number,
            "name": name, "protocol_id": protocol,
        }))
    }
}

/// Una página de receptores, del tamaño que sea: cuántos caben, cuántos hay y registros de
/// 20 bytes con punteros a los textos.
fn receiver_page(reply: &[u8], from: u16) -> Option<Vec<Rx>> {
    let envelope = protocol::response_envelope(reply)?;
    let accepted = [protocol::RESULT_CODE_SUCCESS, protocol::RESULT_CODE_MORE_PAGES].contains(&envelope.result_code);
    if envelope.opcode != protocol::OPCODE_RX_CHANNELS || !accepted {
        return None;
    }
    let (room, used) = (usize::from(*envelope.body.first()?), usize::from(*envelope.body.get(1)?));
    let records = envelope.body.get(2..2 + room * 20)?;
    let texts = protocol::RESPONSE_HEADER_SIZE + 2 + records.len();
    let text = |pointer: u16| {
        let rest = reply.get(usize::from(pointer)..).filter(|_| usize::from(pointer) >= texts)?;
        Some(String::from_utf8_lossy(&rest[..rest.iter().position(|b| *b == 0)?]).into_owned())
    };
    let optional = |pointer: u16| if pointer == 0 { Some(None) } else { text(pointer).map(Some) };
    if used > room {
        return None;
    }
    let read = |(i, r): (usize, &[u8; 20])| {
        let word = |n: usize| u16::from_be_bytes([r[n * 2], r[n * 2 + 1]]);
        let number = word(0);
        (usize::from(number) == usize::from(from) + i).then_some(())?;
        Some(Rx {
            number,
            name: text(word(5))?,
            source: source(optional(word(4))?, optional(word(3))?),
            status: Status::decode(word(7), word(6)),
            media: None,
            can_rename: word(1) & 0x0400 == 0,
        })
    };
    records.as_chunks::<20>().0.iter().take(used).enumerate().map(read).collect()
}

fn source(device: Option<String>, channel: Option<String>) -> Option<Source> {
    let full = |s: Option<String>| s.filter(|s| !s.is_empty());
    Some(Source { device: full(device)?, channel: full(channel)? })
}

/// Si Dante admite ese nombre para un canal.
pub fn check_name(name: &str) -> Result<(), &'static str> {
    use netaudio_core::protocol::NetaudioError::{NameInvalidHyphen, NameTooLong};
    protocol::validate_dante_channel_name(name).map_err(|e| match e {
        NameTooLong => tr("Como mucho, 31 caracteres", "31 characters at most"),
        NameInvalidHyphen => tr("No puede empezar ni acabar en guion o dos puntos", "It cannot start or end with a hyphen or a colon"),
        _ => tr("Solo letras sin acento, números, guiones, «_» y «:», sin espacios", "Only unaccented letters, numbers, hyphens, “_” and “:”, no spaces"),
    })
}
