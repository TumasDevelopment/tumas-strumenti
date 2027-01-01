use crate::Errore;

pub struct Gruppo {
    pub nome: &'static str,
    pub pacchetti: &'static [&'static str],
}

pub const GRUPPI: [Gruppo; 8] = [
    Gruppo {
        nome: "compat",
        pacchetti: &[
            "fuse",
            "fuse-libs",
            "libxcrypt-compat",
            "ncurses-compat-libs",
            "libnsl",
        ],
    },
    Gruppo {
        nome: "python",
        pacchetti: &["python3-pip", "pipx", "python3-tkinter"],
    },
    Gruppo {
        nome: "java",
        pacchetti: &["java-25-openjdk"],
    },
    Gruppo {
        nome: "dotnet",
        pacchetti: &["dotnet-runtime-10.0"],
    },
    Gruppo {
        nome: "opencl",
        pacchetti: &["mesa-libOpenCL"],
    },
    Gruppo {
        nome: "gtk2",
        pacchetti: &["gtk2"],
    },
    Gruppo {
        nome: "qt5",
        pacchetti: &["qt5-qtbase-gui"],
    },
    Gruppo {
        nome: "windows",
        pacchetti: &["winetricks", "cabextract"],
    },
];

pub(crate) fn pacchetti_validati(gruppi: &[String]) -> Result<Vec<&'static str>, Errore> {
    if gruppi.is_empty()
        || gruppi.len() > GRUPPI.len()
        || gruppi
            .iter()
            .any(|nome| !GRUPPI.iter().any(|gruppo| gruppo.nome == nome))
    {
        return Err(Errore::ArgomentiNonValidi(
            "Gruppi di librerie non validi.".into(),
        ));
    }

    Ok(GRUPPI
        .iter()
        .filter(|gruppo| gruppi.iter().any(|nome| gruppo.nome == nome))
        .flat_map(|gruppo| gruppo.pacchetti.iter().copied())
        .collect())
}

#[cfg(test)]
mod prove {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn nomi_e_pacchetti_sono_unici() {
        let mut nomi = HashSet::new();
        let mut pacchetti = HashSet::new();
        for gruppo in GRUPPI {
            assert!(
                nomi.insert(gruppo.nome),
                "Gruppo duplicato: {}",
                gruppo.nome
            );
            assert!(
                !gruppo.pacchetti.is_empty(),
                "Gruppo vuoto: {}",
                gruppo.nome
            );
            for pacchetto in gruppo.pacchetti {
                assert!(
                    pacchetti.insert(pacchetto),
                    "Pacchetto duplicato: {pacchetto}"
                );
            }
        }
    }
}
