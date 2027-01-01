# NanoPott

High-speed Rust photo culler, zero-byte Reflink/Hardlink copier, and bit-exact lossless JPEG + compact proxy archiver for **Windows 10+** and **macOS** (Apple Silicon & Intel).

## Architecture

- **`crates/nanopott-core`** — Pure Rust engine:
  - Parallel folder scanner (`walkdir` + `rayon`) supporting `JPG`, `JPEG`, `HEIC`, `HEIF`, `HIF`
  - Fast EXIF reader (`kamadak-exif`) + embedded EXIF thumbnails for the filmstrip
  - HEIC/HEIF decoding through the operating system (Windows Imaging Component, macOS ImageIO)
  - 3-stage exact deduplication (size bucketing → 64 KB head/tail hash → full **BLAKE3**)
  - Burst sequence clustering (EXIF timestamp delta + 64-bit dHash) with center-weighted Laplacian sharpness measured on 1024 px frames
  - 3-tier copy engine for **`M` shortcut**: **Reflink (CoW)** on macOS APFS / Windows ReFS → **Hardlink (0-byte)** on Windows NTFS same volume → **Atomic Full Copy** cross-volume, with BLAKE3 collision handling and **Undo**
  - Modular lossless JPEG recompression (`LosslessCodec` trait) starting with **Microsoft `lepton_jpeg`** (~20–23% lossless savings, 100% bit-exact restore, ready for future JPEG XL plugin)
  - **`.npot`** content-addressed, Zstd-indexed archive format (lossless keepers + compact ~95% smaller proxies for rejected burst frames + 0-byte deduplicated refs + full BLAKE3 verify & restore)
  - Photos decoded at the same time share a memory budget of half the free memory, measured again all the time
  - Double-click a `.npot` file to open it, or right-click and choose **Extract to a folder** (Windows; turn it on in the app under Archive > Open an archive)
- **`crates/nanopott-cli`** — Command-line tool (`analyze`, `copy`, `probe`, `export-proxies`, `pack`, `inspect`, `extract`, `verify`, `restore`, `benchmark`)
- **`src-tauri`** — Tauri v2 desktop shell: `commands/` (what the UI can ask for), `state.rs` (session and background saving), `images.rs` (the `npimg://` image protocol)
- **`src/`** — React UI in Indonesian and English (`i18n/` holds every text): `photos.ts` and `shortcuts.ts` hold the logic without React, `hooks/` the state and the backend calls, `components/` what is drawn; `demo.ts` holds sample data for `pnpm dev` in a browser and is never part of a build

## Quick Start

### Prerequisites
- Rust toolchain (`rustc` + `cargo`)
- Node.js 20+ & `pnpm`
- Windows 10+ (WebView2 built-in; *HEIF Image Extensions* and *HEVC Video Extensions* from the Microsoft Store for HEIC photos) or macOS 11+ (Apple ImageIO HEIF built-in)

### Development (Desktop App)
```bash
pnpm install
pnpm tauri dev
```

### Checks
```bash
pnpm build    # also checks the types; the desktop crate needs the result
pnpm lint
pnpm test
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
`.github/workflows/ci.yml` runs all of them, and a production build, on Windows and macOS. `crates/nanopott-core/tests/data/version-1.npot` was written by the first version: archives like it must stay readable.

### Production Build (Windows `.msi`/`.exe` or macOS `.dmg`/`.app`)
```bash
pnpm tauri build
```

### CLI Usage
```bash
# Analyze a photo folder (counts, exact duplicates, burst sequences)
cargo run --release -p nanopott-cli -- analyze "D:/Photos/Trip"

# Run full throughput & compression benchmark (scan + dedup + bursts + pack + parallel verify)
cargo run --release -p nanopott-cli -- benchmark "D:/Photos/Trip"

# Export standalone compact lossy proxies (~95% smaller)
cargo run --release -p nanopott-cli -- export-proxies "D:/Photos/Trip" "D:/Proxies"

# Pack a streaming .npot archive. Burst frames other than the sharpest are stored as small lossy
# proxies; add --keep-bursts to keep every photo bit-exact
cargo run --release -p nanopott-cli -- pack "D:/Photos/Trip" "D:/Archives/trip.npot"

# Inspect manifest & list entries instantaneously (<5 ms)
cargo run --release -p nanopott-cli -- inspect "D:/Archives/trip.npot" --list

# Random-access extract a single bit-exact photo by entry index
cargo run --release -p nanopott-cli -- extract "D:/Archives/trip.npot" 0 "D:/SingleExtract"

# Verify bit-exact integrity of every blob in parallel
cargo run --release -p nanopott-cli -- verify "D:/Archives/trip.npot"

# Restore bit-exact keepers in parallel
cargo run --release -p nanopott-cli -- restore "D:/Archives/trip.npot" "D:/Restored" --keepers-only
```

`export-proxies`, `pack`, `verify` and `restore` end with exit code 1 when a photo could not be read, is damaged or is missing in the result; the reasons are on stderr. Everything that is intact is still written.

## Keyboard Shortcuts (Desktop App)
| Key | Action |
| :--- | :--- |
| `←` / `→` | Navigate previous / next photo (with `N-1..N+3` preloading) |
| `M` | Instant Copy to Saved Output Folder (Reflink → Hardlink → Copy) |
| `Ctrl+Z` / `Cmd+Z` | Undo last `M` copy (removes destination file) |
| `K` | Mark as **Keeper** (lossless bit-exact archive) |
| `X` | Mark as **Reject** (compact lossy proxy or drop) |
| `Space` | Toggle **100% pixel zoom** to inspect focus sharpness |
| `G` | Toggle Loupe + Filmstrip vs Virtualized Contact Sheet Grid |
| `1` / `2` / `3` / `4` | Switch between Cull, Bursts, Duplicates, and Archive `.npot` tabs |

## Good to Know
- **Hardlinks share one file.** On NTFS, `M` within one drive creates a hardlink: editing the photo in the output folder also changes the original. Choose *Reflink → Independent Full Copy* in Settings if you edit in place.
- **Your files are never overwritten by a restore, a small copy or an undo.** Restoring and making small copies add `_2` to the name when a different file is already there; a new archive never replaces an existing file; undo keeps a copy that was edited or whose original is gone.
- Settings, culling decisions and thumbnails live in the user profile. Set `NANOPOTT_DATA_DIR` to keep them in a folder of your choice.
- The language button (ID / EN) is in the top bar; the first start follows the language of the system. **Refresh** (`F5`) reads the open folder again and keeps every mark.
- **Start new** closes the folder and returns to the start page, where the last five folders are listed; its marks stay saved. It can also start the same folder over, which clears its marks and search results. Both forget the copy folder, and neither changes a photo.

## License
MIT, see [LICENSE](LICENSE).
