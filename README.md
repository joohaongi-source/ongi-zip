# ONGI ZIP

> **[한국어 설명서 보기 (README.ko.md)](./README.ko.md)**

**ONGI ZIP** is a fast, lightweight, ad-free Windows x64 archive manager built in Rust (`eframe`/`egui`).
Free for personal, commercial, educational, and public-sector use — with **no ads, no sign-in, no paid tiers, no telemetry, and no bundled software**.

---

## Download (v0.5.1)

Download from the **[Latest Release](https://github.com/joohaongi-source/ongi-zip/releases/latest)**:

- **`ONGI.ZIP.Setup.0.5.1.exe`** — Standard Windows installer
  - Default install path: `C:\Program Files\ONGI\ONGI ZIP`
  - Includes a **folder selection step** (`[Browse]`) so you can install anywhere you prefer
  - Optional Desktop shortcut & Windows Explorer right-click menu registration
- **`ONGI-ZIP-Work.exe`** — Portable single-file executable (no installation required)
- **`ONGI-ZIP-Work-Source.zip`** — Full source archive
- **`NOTICE.txt`** — Copyright and license texts for third-party code and fonts

### Before You Install

- **Windows may show "Windows protected your PC".** The app is not signed with a paid certificate. If you downloaded it from this page, choose **More info → Run anyway**.
- **On Windows 11, the right-click items appear under "Show more options" (Shift+F10)** as separate entries. The first-level `ONGI ZIP >` submenu needs a signature that the PC trusts, so the downloaded installer alone does not add it.
- This is a preview build. Some features were checked on Windows 11. Windows 10 has not been tested. Keep a copy of important files. The app's interface is in Korean.
- Problems? Please open an [issue](https://github.com/joohaongi-source/ongi-zip/issues).

---

## Key Features

- **Fast Compression & Extraction**: Supports `ZIP`, `7Z`, `TAR`, `TAR.GZ`, `TAR.XZ`, `GZ`, `XZ`, `BZ2`, and `ZST` (multi-threaded Zstd).
- **Additional Read Support**: Opens `JAR`, `APK`, `ZIPX`, `TGZ`, `TBZ`, `TBZ2`, `TXZ`, `CAB`, `RAR` (RAR5, encrypted and multi-volume), `ISO`, and basic unencrypted `ALZ`/`EGG` archives.
- **Smart Auto-Extract**: Automatically creates a subfolder when an archive has multiple top-level items so your folder stays clean.
- **Built-in Image Preview & Encoding Switch**: Preview images directly inside archives without extracting; switch filename encoding (`F5`) to fix garbled Korean/CJK filenames cleanly.
- **AES-256 Encryption & Integrity Test**: Create password-protected `ZIP`/`7Z` archives and test archive integrity with `Ctrl+T`.
- **Explorer Right-Click Integration**: Compress or extract in one click, without a settings window (see "Before You Install" for where the items appear).
- **Drag-Out Extraction & Double-Click Open**: Drag files from an archive to the desktop or a folder, or open documents and images without extracting.
- **Numeric Split & Join (`.001`)**: Split large archives by MiB and recombine with SHA-256 verification.

---

## What's New in v0.5.1 (2027-01-01)

- Faster compression of folders with many small files. Extraction speed is unchanged.

## What's New in v0.5.0 (2027-01-01)

- Opens and extracts RAR and ISO. If a folder with the same name exists, extracts to a new one such as `Photos (2)`.
- New look with large icons and a dark navy default theme; the seven themes now have clearly different colors.
- Faster compression of many mid-size files, and faster extraction of large ZIPs made by ONGI ZIP.
- RAR/ISO extraction and the new themes have not been checked on a real PC yet.

## What's New in v0.4.1 (2027-01-01)

- Explorer right-click jobs open only a small window with a progress bar and options.
- Faster ZIP compression of large files, and faster extraction of archives with many small files.

## What's New in v0.3.0 (2026-12-31)

- Drag-out extraction and double-click open. PCs already registered for the Windows 11 first-level menu also get an `ONGI ZIP >` submenu.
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
| `RAR`, `ISO` | — | Yes (RAR5, encrypted, multi-volume / UDF 1.x, Joliet, Rock Ridge) |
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
Third-party code and font licenses are in [NOTICE.txt](./NOTICE.txt); the dependency list is in [inventory.tsv](./inventory.tsv). See [라이선스.md](./라이선스.md) for details.
