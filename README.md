# ONGI ZIP

> **[한국어 설명서 보기 (README.ko.md)](./README.ko.md)**

**ONGI ZIP** is a fast, lightweight, ad-free Windows x64 archive manager built in Rust (`eframe`/`egui`).
Free for personal, commercial, educational, and public-sector use — with **no ads, no sign-in, no paid tiers, no telemetry, and no bundled software**.

---

## Download (v0.3.0)

Download from the **[Latest Release](https://github.com/joohaongi-source/ongi-zip/releases/latest)**:

- **`ONGI.ZIP.Setup.0.3.0.exe`** — Standard Windows installer
  - Default install path: `C:\Program Files\ONGI\ONGI ZIP`
  - Includes a **folder selection step** (`[Browse]`) so you can install anywhere you prefer
  - Optional Desktop shortcut & Windows Explorer right-click menu registration
- **`ONGI-ZIP-Work.exe`** — Portable single-file executable (no installation required)
- **`ONGI-ZIP-Work-Source.zip`** — Full source archive

---

## Key Features

- **Fast Compression & Extraction**: Supports `ZIP`, `7Z`, `TAR`, `TAR.GZ`, `TAR.XZ`, `GZ`, `XZ`, `BZ2`, and `ZST` (multi-threaded Zstd).
- **Additional Read Support**: Opens `JAR`, `APK`, `ZIPX`, `TGZ`, `TBZ`, `TBZ2`, `TXZ`, `CAB`, and basic unencrypted `ALZ`/`EGG` archives.
- **Smart Auto-Extract**: Automatically creates a subfolder when an archive has multiple top-level items so your folder stays clean.
- **Built-in Image Preview & Encoding Switch**: Preview images directly inside archives without extracting; switch filename encoding (`F5`) to fix garbled Korean/CJK filenames cleanly.
- **AES-256 Encryption & Integrity Test**: Create password-protected `ZIP`/`7Z` archives and test archive integrity with `Ctrl+T`.
- **Explorer Right-Click Integration**: Compress, extract, or test from the `ONGI ZIP >` submenu in one click.
- **Drag-Out Extraction & Double-Click Open**: Drag files from an archive to the desktop or a folder, or open documents and images without extracting.
- **Numeric Split & Join (`.001`)**: Split large archives by MiB and recombine with SHA-256 verification.

---

## What's New in v0.3.0 (2026-12-31)

- Drag-out extraction, double-click open, and an `ONGI ZIP >` Explorer submenu.
- One-click compress and extract from Explorer, and faster handling of archives with many files.
- Asks again after a wrong password; duplicate and non-working menu items removed.

Full notes (Korean): [CHANGELOG.md](./CHANGELOG.md)

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + N` | New archive (add files or folders) |
| `Ctrl + E` | Extract all |
| `Ctrl + T` | Test archive integrity |
| `F5` | Preferences (encoding, Explorer menu options) |

---

## Supported Formats

| Format | Create | Open / Extract |
|---|:---:|:---:|
| `ZIP` | Yes | Yes (incl. AES-256) |
| `7Z` | Yes | Yes (LZMA2, LZMA, PPMd, solid, encrypted) |
| `TAR`, `TAR.GZ`, `TAR.XZ` | Yes | Yes |
| `GZ`, `XZ`, `BZ2`, `ZST` | Single file | Yes |
| `JAR`, `APK`, `ZIPX`, `TGZ`, `TBZ`, `TBZ2`, `TXZ`, `CAB` | — | Read / Extract |
| `ALZ`, `EGG` | — | Basic unencrypted single-block read |
| `.001` numeric split | Yes | Join |

---

## Build from Source

Requires Rust toolchain (`cargo`) and Windows 10/11 x64:

```powershell
cargo build --release
```

Installer script is located in `installer/Setup.nsi` (built with NSIS 3.x).

---

## License

Free to use for personal, commercial, educational, and public-sector purposes.
Third-party crate licenses are listed in `NOTICE.txt` and `inventory.tsv` included in the release package. See [라이선스.md](./라이선스.md) for details.
