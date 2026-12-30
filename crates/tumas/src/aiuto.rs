use clap::{Command, CommandFactory};

use crate::{
    Cli,
    lingua::{Lingua, lingua},
};

const MODELLO_INGLESE: &str = "{about}\n\nUsage: {usage}\n\n{all-args}";
const RIEPILOGO_JSON: &str = "Print the summary as JSON";
const ELENCO_JSON: &str = "Print the list as JSON";
const CONFERMA_FLATPAK: &str = "Do not ask flatpak for confirmation";

pub(crate) fn comando_localizzato() -> Command {
    let comando = Cli::command();
    if lingua() == Lingua::Italiano {
        return comando;
    }

    // Gli usi sono condivisi. Clap propaga ai sottocomandi le opzioni globali
    // con le descrizioni impostate qui.
    descrivi(comando, "Tools for Tumas OS")
        .mut_arg("aiuto", |arg| {
            arg.help_heading("Options").help("Print this help")
        })
        .mut_arg("versione", |arg| {
            arg.help_heading("Options").help("Print tumas version")
        })
        .mut_subcommand("version", |cmd| {
            descrivi(cmd, "Show the system name and version")
        })
        .mut_subcommand("status", |cmd| {
            descrivi_json(cmd, "Show the system image status", RIEPILOGO_JSON)
        })
        .mut_subcommand("update", |cmd| {
            descrivi(cmd, "Prepare the system update for the next reboot")
        })
        .mut_subcommand("rollback", |cmd| {
            descrivi(
                cmd,
                "Prepare the rollback to the previous version for the next reboot",
            )
        })
        .mut_subcommand("theme", tema)
        .mut_subcommand("install", |cmd| {
            descrivi(cmd, "Install an application from Flathub").mut_arg("si", |arg| {
                arg.help_heading("Options").help(CONFERMA_FLATPAK)
            })
        })
        .mut_subcommand("remove", |cmd| {
            descrivi(cmd, "Remove an installed application").mut_arg("si", |arg| {
                arg.help_heading("Options").help(CONFERMA_FLATPAK)
            })
        })
        .mut_subcommand("list", |cmd| {
            descrivi(cmd, "List the installed applications")
        })
        .mut_subcommand("search", |cmd| {
            descrivi(cmd, "Search applications on Flathub")
        })
        .mut_subcommand("compat", compat)
        .mut_subcommand("migrate", migrazione)
        .mut_subcommand("hardware", |cmd| {
            descrivi_json(cmd, "Show a PC summary for diagnostics", RIEPILOGO_JSON)
        })
        .mut_subcommand("codec", codec)
        .mut_subcommand("libs", librerie)
        .mut_subcommand("report", report)
}

fn descrivi(comando: Command, descrizione: &'static str) -> Command {
    let comando = comando.about(descrizione).help_template(MODELLO_INGLESE);
    if comando.has_subcommands() {
        comando.subcommand_help_heading("Commands")
    } else {
        comando
    }
}

fn descrivi_json(comando: Command, descrizione: &'static str, json: &'static str) -> Command {
    descrivi(comando, descrizione).mut_arg("json", |arg| arg.help_heading("Options").help(json))
}

fn tema(comando: Command) -> Command {
    descrivi(
        comando,
        "Manage the Plasma theme and lock screen background",
    )
    .mut_subcommand("list", |cmd| descrivi(cmd, "List the available palettes"))
    .mut_subcommand("set", |cmd| descrivi(cmd, "Set the palette and variant"))
    .mut_subcommand("boot", |cmd| {
        descrivi(cmd, "Set the boot theme for the next reboot")
    })
}

fn compat(comando: Command) -> Command {
    descrivi(
        comando,
        "Run Windows programs and show the available support",
    )
    .mut_subcommand("run", |cmd| {
        descrivi(cmd, "Run a Windows program with Bottles or Wine")
    })
    .mut_subcommand("status", |cmd| {
        descrivi_json(
            cmd,
            "Show the support status for Windows programs",
            "Print the status as JSON",
        )
    })
    .mut_subcommand("list", |cmd| {
        descrivi_json(cmd, "List Windows programs and their support", ELENCO_JSON)
    })
    .mut_subcommand("dualboot", |cmd| {
        descrivi_json(cmd, "Show dual boot hints with Windows", RIEPILOGO_JSON)
    })
    .mut_subcommand("vm", |cmd| {
        descrivi_json(
            cmd,
            "Show the checks for Windows in a virtual machine",
            RIEPILOGO_JSON,
        )
    })
    .mut_subcommand("add", |cmd| {
        descrivi_json(
            cmd,
            "Install the Microsoft components for Windows programs",
            ELENCO_JSON,
        )
        .mut_arg("accetta_licenza", |arg| {
            arg.help_heading("Options")
                .help("Accept the licenses without asking")
        })
    })
}

fn migrazione(comando: Command) -> Command {
    descrivi(comando, "Copy files from Windows to Tumas OS")
        .mut_subcommand("find", |cmd| {
            descrivi_json(cmd, "List the Windows user profiles", ELENCO_JSON)
        })
        .mut_subcommand("copy", |cmd| {
            descrivi_json(
                cmd,
                "Copy the Windows profile files into the user folders",
                RIEPILOGO_JSON,
            )
            .mut_arg("da", |arg| {
                arg.help_heading("Options")
                    .help("Windows user profile folder to copy")
            })
            .mut_arg("onedrive", |arg| {
                arg.help_heading("Options")
                    .help("Also copy Desktop, Documents and Pictures from OneDrive")
            })
            .mut_arg("cartelle", |arg| {
                arg.help_heading("Options").help(
                    "Folders to copy, separated by commas: desktop, documents, pictures, music, videos, downloads",
                )
            })
            .mut_arg("prova", |arg| {
                arg.help_heading("Options")
                    .help("Show what would be copied without writing anything")
            })
        })
}

fn codec(comando: Command) -> Command {
    descrivi(comando, "Manage the system H.264 (OpenH264) codec")
        .mut_subcommand("status", |cmd| {
            descrivi_json(cmd, "Show the H.264 codec status", RIEPILOGO_JSON)
        })
        .mut_subcommand("enable", |cmd| descrivi(cmd, "Enable the H.264 codec"))
        .mut_subcommand("disable", |cmd| descrivi(cmd, "Disable the H.264 codec"))
        .mut_subcommand("license", |cmd| {
            descrivi(cmd, "Show the H.264 codec license")
        })
}

fn librerie(comando: Command) -> Command {
    descrivi(comando, "Manage the additional libraries of Tumas OS")
        .mut_subcommand("list", |cmd| {
            descrivi_json(cmd, "List the available library groups", ELENCO_JSON)
        })
        .mut_subcommand("install", |cmd| {
            descrivi(cmd, "Install one or more library groups")
        })
        .mut_subcommand("remove", |cmd| {
            descrivi(cmd, "Remove one or more library groups")
        })
}

fn report(comando: Command) -> Command {
    descrivi(
        comando,
        "Create a text file with technical data for support",
    )
    .mut_arg("output", |arg| {
        arg.help_heading("Options")
            .help("File to write the report to")
    })
}
