use std::net::Ipv4Addr;

use netaudio_core::subscription_status;
use serde::{Deserialize, Serialize};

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
            Some(id) => spanish(id).unwrap_or(s.label).to_owned(),
            None => format!("Estado desconocido (0x{code:04x})"),
        };
        Status { health, text }
    }
}

fn spanish(id: &str) -> Option<&'static str> {
    Some(match id {
        "NONE" => "Sin conectar",
        "IDLE" => "En reposo",
        "DYNAMIC" => "Conectado (unicast)",
        "STATIC" => "Conectado (multicast)",
        "MANUAL" => "Conectado (a mano)",
        "SUBSCRIBE_SELF" => "Conectado a sí mismo",
        "RESOLVED" | "IN_PROGRESS" => "Conectando…",
        "UNRESOLVED" => "El emisor no está en la red",
        "RESOLVED_NONE" => "Ese canal emisor no existe en la red",
        "RESOLVE_FAIL" => "Fallo al buscar el emisor",
        "NO_CONNECTION" => "No se llega al emisor",
        "CHANNEL_FORMAT" => "Distinta frecuencia de muestreo o formato",
        "BUNDLE_FORMAT" => "El flujo multicast tiene un formato que el receptor no admite",
        "CHANNEL_LATENCY" => "El emisor pide más latencia de la que admite el receptor",
        "CLOCK_DOMAIN" => "Los equipos están en dominios de reloj distintos",
        "NO_RX" => "El receptor no admite más flujos",
        "NO_TX" => "El emisor no admite más flujos",
        "TX_FANOUT_LIMIT_REACHED" => "El emisor no admite más flujos unicast",
        "RX_FAIL" => "Fallo en el receptor",
        "TX_FAIL" => "Fallo en el emisor",
        "QOS_FAIL_RX" => "Demasiado tráfico para el receptor",
        "QOS_FAIL_TX" => "Demasiado tráfico para el emisor",
        "RX_LINK_DOWN" => "El receptor no tiene red",
        "TX_LINK_DOWN" => "El emisor no tiene red",
        "TX_REJECTED_ADDR" => "El emisor no llega a la dirección del receptor",
        "INVALID_CHANNEL" => "Canal no válido",
        "SUBSCRIBE_SELF_POLICY" => "El equipo no permite conectarse a sí mismo",
        "TX_ACCESS_CONTROL_DENIED" => "El emisor no da permiso",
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
