# tumas-strumenti

Strumenti di sistema di Tumas OS (Fase 3 del piano, `tumas-docs/PIANO.md`):

- **`tumas`**: il comando da terminale (`versione`, `stato`, `theme`, poi `update`, `rollback`, `install`);
- **`tumasd`**: il servizio di sistema su D-Bus, con le autorizzazioni di polkit (dal giro 0.3.2).

Linguaggio: Rust (toolchain di Fedora, 1.100). Le librerie usate sono fissate in `Cargo.lock`;
ogni libreria nuova va approvata prima di essere aggiunta.

I binari vengono compilati nell'immagine di Tumas OS (`tumas-image`), in una fase di
costruzione separata del Containerfile.
