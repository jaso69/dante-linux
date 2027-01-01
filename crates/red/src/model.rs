use std::net::Ipv4Addr;

use netaudio_core::subscription_status;
use serde::{Deserialize, Serialize};

use crate::idioma::tr;
use crate::t;

/// Un canal emisor, por nombre: así es como Dante guarda las conexiones.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Source {
    pub device: String,
    pub channel: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Idle,
    Good,
    Working,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub health: Health,
    pub text: String,
}

impl Status {
    pub fn decode(code: u16, receiver: u16) -> Status {
        let s = subscription_status::decode(code, Some(receiver));
        let health = match s.severity {
            "ok" => Health::Good,
            "none" => Health::Idle,
            "progress" => Health::Working,
            // Un código desconocido no puede pasar por bueno.
            _ => Health::Bad,
        };
        let text = match s.status {
            Some(id) => explain(id).unwrap_or(s.label).to_owned(),
            None => t!("Estado desconocido (0x{code:04x})", "Unknown status (0x{code:04x})"),
        };
        Status { health, text }
    }
}

fn explain(id: &str) -> Option<&'static str> {
    Some(match id {
        "NONE" => tr("Sin conectar", "Not connected"),
        "IDLE" => tr("En reposo", "Idle"),
        "DYNAMIC" => tr("Conectado (unicast)", "Connected (unicast)"),
        "STATIC" => tr("Conectado (multicast)", "Connected (multicast)"),
        "MANUAL" => tr("Conectado (a mano)", "Connected (manual)"),
        "SUBSCRIBE_SELF" => tr("Conectado a sí mismo", "Connected to itself"),
        "RESOLVED" | "IN_PROGRESS" => tr("Conectando…", "Connecting…"),
        "UNRESOLVED" => tr("El emisor no está en la red", "The transmitter is not on the network"),
        "RESOLVED_NONE" => tr("Ese canal emisor no existe en la red", "That transmit channel does not exist on the network"),
        "RESOLVE_FAIL" => tr("Fallo al buscar el emisor", "Failed to look up the transmitter"),
        "NO_CONNECTION" => tr("No se llega al emisor", "The transmitter cannot be reached"),
        "CHANNEL_FORMAT" => tr("Distinta frecuencia de muestreo o formato", "Different sample rate or format"),
        "BUNDLE_FORMAT" => tr("El flujo multicast tiene un formato que el receptor no admite", "The multicast flow has a format the receiver does not support"),
        "CHANNEL_LATENCY" => tr("El emisor pide más latencia de la que admite el receptor", "The transmitter needs more latency than the receiver supports"),
        "CLOCK_DOMAIN" => tr("Los equipos están en dominios de reloj distintos", "The devices are in different clock domains"),
        "NO_RX" => tr("El receptor no admite más flujos", "The receiver cannot take more flows"),
        "NO_TX" => tr("El emisor no admite más flujos", "The transmitter cannot take more flows"),
        "TX_FANOUT_LIMIT_REACHED" => tr("El emisor no admite más flujos unicast", "The transmitter cannot take more unicast flows"),
        "RX_FAIL" => tr("Fallo en el receptor", "Receiver failure"),
        "TX_FAIL" => tr("Fallo en el emisor", "Transmitter failure"),
        "QOS_FAIL_RX" => tr("Demasiado tráfico para el receptor", "Too much traffic for the receiver"),
        "QOS_FAIL_TX" => tr("Demasiado tráfico para el emisor", "Too much traffic for the transmitter"),
        "RX_LINK_DOWN" => tr("El receptor no tiene red", "The receiver has no network link"),
        "TX_LINK_DOWN" => tr("El emisor no tiene red", "The transmitter has no network link"),
        "TX_REJECTED_ADDR" => tr("El emisor no llega a la dirección del receptor", "The transmitter cannot reach the receiver's address"),
        "INVALID_CHANNEL" => tr("Canal no válido", "Invalid channel"),
        "SUBSCRIBE_SELF_POLICY" => tr("El equipo no permite conectarse a sí mismo", "The device does not allow connecting to itself"),
        "TX_ACCESS_CONTROL_DENIED" => tr("El emisor no da permiso", "The transmitter denies access"),
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rx {
    pub number: u16,
    pub name: String,
    pub source: Option<Source>,
    pub status: Status,
    /// Solo en los equipos modernos, que lo piden de vuelta al conectar.
    pub media: Option<u16>,
    pub can_rename: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tx {
    pub number: u16,
    /// El que se ve y con el que se conecta.
    pub name: String,
    /// El de fábrica: las conexiones antiguas pueden seguir usándolo.
    pub factory: String,
}

impl Tx {
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name) || self.factory.eq_ignore_ascii_case(name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub ip: Ipv4Addr,
    pub port: u16,
    /// «arcp_vers», tal como lo anuncia.
    pub version: String,
    pub maker: String,
    pub model: String,
    /// Contestó la última vez.
    pub online: bool,
    /// Se le han leído los canales al menos una vez.
    pub ready: bool,
    pub error: Option<String>,
    pub sample_rate: Option<u32>,
    pub latency_ms: Option<f32>,
    pub rx: Vec<Rx>,
    pub tx: Vec<Tx>,
}

/// Lo que se le pide a un canal receptor. `None` lo desconecta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub rx: u16,
    pub source: Option<Source>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rx,
    Tx,
}
