use std::{env, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq)]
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
        for variabile in ["TUMAS_LINGUA", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Some(valore) = env::var_os(variabile)
                && let Some(prefisso) = valore.as_encoded_bytes().get(..2)
            {
                if prefisso.eq_ignore_ascii_case(b"it") {
                    return Lingua::Italiano;
                }
                if prefisso.eq_ignore_ascii_case(b"en") {
                    return Lingua::Inglese;
                }
            }
        }
        Lingua::Italiano
    })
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
