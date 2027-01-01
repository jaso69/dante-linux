//! El idioma de la ventana y de la ayuda del terminal: el del sistema, o el que se elija con el botón.

use clap::Command;
use patchred_red::idioma;

use crate::presets::config;

/// El elegido, guardado en ~/.config/patchred/idioma.
pub fn load() -> bool {
    let saved = config().ok().and_then(|f| std::fs::read_to_string(f.join("idioma")).ok());
    match saved.as_deref().map(str::trim) {
        Some("en") => true,
        Some("es") => false,
        _ => idioma::system_is_english(),
    }
}

/// Si no se puede guardar, vale hasta cerrar la ventana.
pub fn choose(english: bool) {
    idioma::set_english(english);
    if let Ok(folder) = config() {
        let _ = std::fs::create_dir_all(&folder);
        let _ = std::fs::write(folder.join("idioma"), if english { "en\n" } else { "es\n" });
    }
}

/// La ayuda de `--help`. En español ya está en `Cli`.
pub fn command(cli: Command) -> Command {
    if !idioma::english() {
        return cli;
    }
    cli.about("PatchRed: Dante audio connections. With no arguments, it opens the window.")
        .mut_arg("interfaz", |a| a.long("interface").alias("interfaz").value_name("CARD").help("Look only through this network card (name or IP)"))
        .mut_arg("simulado", |a| a.long("simulated").alias("simulado").help("Only the fake devices of `patchred-sim`, on this computer"))
        .mut_subcommand("lista", |c| c.about("Show the devices and their connections"))
        .mut_subcommand("conectar", |c| {
            c.about("Connect a transmit channel to a receive channel")
                .mut_arg("emisor", |a| a.value_name("TRANSMITTER"))
                .mut_arg("canal", |a| a.value_name("CHANNEL"))
                .mut_arg("receptor", |a| a.value_name("RECEIVER"))
                .mut_arg("numero", |a| a.value_name("NUMBER"))
        })
        .mut_subcommand("desconectar", |c| {
            c.about("Disconnect a receive channel").mut_arg("receptor", |a| a.value_name("RECEIVER")).mut_arg("numero", |a| a.value_name("NUMBER"))
        })
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, FromArgMatches};

    use crate::Cli;

    /// Las órdenes y opciones valen en los dos idiomas, sea cual sea el de la ayuda.
    #[test]
    fn orders_work_in_both_languages() {
        for args in [["patchred", "--interfaz", "eth0", "desconectar", "Mesa", "1"], ["patchred", "--interface", "eth0", "disconnect", "Mesa", "1"]] {
            let cli = Cli::from_arg_matches(&Cli::command().try_get_matches_from(args).unwrap()).unwrap();
            assert_eq!(cli.interfaz.as_deref(), Some("eth0"));
            assert!(matches!(cli.orden, Some(crate::Orden::Desconectar { numero: 1, .. })));
        }
    }
}
