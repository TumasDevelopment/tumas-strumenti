use std::{env, ffi::OsString, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lingua {
    Italiano,
    Inglese,
}

#[cfg(test)]
thread_local! {
    static LINGUA_FORZATA: std::cell::Cell<Option<Lingua>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn forza_lingua(lingua: Option<Lingua>) {
    LINGUA_FORZATA.set(lingua);
}

#[cfg(test)]
pub(crate) fn lingua_forzata() -> Option<Lingua> {
    LINGUA_FORZATA.get()
}

pub(crate) fn lingua() -> Lingua {
    #[cfg(test)]
    if let Some(lingua) = lingua_forzata() {
        return lingua;
    }

    static LINGUA: OnceLock<Lingua> = OnceLock::new();
    *LINGUA.get_or_init(|| {
        lingua_dai_valori(["TUMAS_LINGUA", "LC_ALL", "LC_MESSAGES", "LANG"].map(env::var_os))
    })
}

fn lingua_dai_valori(valori: [Option<OsString>; 4]) -> Lingua {
    for valore in valori.into_iter().flatten() {
        if let Some(prefisso) = valore.as_encoded_bytes().get(..2) {
            if prefisso.eq_ignore_ascii_case(b"it") {
                return Lingua::Italiano;
            }
            if prefisso.eq_ignore_ascii_case(b"en") {
                return Lingua::Inglese;
            }
        }
    }
    Lingua::Inglese
}

macro_rules! testo_statico {
    ($italiano:literal, $inglese:literal $(,)?) => {
        match $crate::lingua::lingua() {
            $crate::lingua::Lingua::Italiano => $italiano,
            $crate::lingua::Lingua::Inglese => $inglese,
        }
    };
}

macro_rules! testo {
    ($italiano:literal, $inglese:literal $(,)?) => {
        String::from($crate::lingua::testo_statico!($italiano, $inglese))
    };
    ($italiano:literal, $inglese:literal, $($argomenti:tt)+) => {
        match $crate::lingua::lingua() {
            $crate::lingua::Lingua::Italiano => format!($italiano, $($argomenti)+),
            $crate::lingua::Lingua::Inglese => format!($inglese, $($argomenti)+),
        }
    };
}

pub(crate) use {testo, testo_statico};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inglese_senza_variabili() {
        assert_eq!(lingua_dai_valori([None, None, None, None]), Lingua::Inglese);
    }

    #[test]
    fn inglese_con_locale_non_riconosciuto() {
        for valore in ["C", "POSIX", "C.UTF-8", "fr_FR.UTF-8", "de_DE.UTF-8", ""] {
            assert_eq!(
                lingua_dai_valori([None, None, None, Some(valore.into())]),
                Lingua::Inglese,
                "{valore:?}"
            );
        }
    }

    #[test]
    fn italiano_con_prefisso_it() {
        for valore in ["it_IT.UTF-8", "IT"] {
            assert_eq!(
                lingua_dai_valori([None, None, None, Some(valore.into())]),
                Lingua::Italiano,
                "{valore:?}"
            );
        }
    }

    #[test]
    fn tumas_lingua_precede_lc_all() {
        for (tumas, lc_all, attesa) in [
            ("it", "en_US.UTF-8", Lingua::Italiano),
            ("en", "it_IT.UTF-8", Lingua::Inglese),
        ] {
            assert_eq!(
                lingua_dai_valori([Some(tumas.into()), Some(lc_all.into()), None, None]),
                attesa,
                "{tumas:?}, {lc_all:?}"
            );
        }
    }

    #[test]
    fn salta_tumas_lingua_vuota() {
        assert_eq!(
            lingua_dai_valori([Some("".into()), None, Some("it_IT".into()), None]),
            Lingua::Italiano
        );
    }

    #[test]
    fn override_limitato_al_thread() {
        forza_lingua(Some(Lingua::Inglese));
        assert_eq!(testo_statico!("italiano", "English"), "English");
        assert!(
            std::thread::spawn(|| lingua_forzata().is_none())
                .join()
                .unwrap()
        );
        forza_lingua(Some(Lingua::Italiano));
        assert_eq!(testo!("Valore {n}", "Value {n}", n = 1), "Valore 1");
        forza_lingua(None);
        assert!(lingua_forzata().is_none());
    }
}
