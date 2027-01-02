# Architecture

[← Back to the README](../README.md)

NanoPott is one Rust engine with two front ends: a desktop app and a command-line tool. `nanopott-trial` is not part of either: it measures [small face and eye models](face-models.md).

```mermaid
flowchart LR
  UI["React UI<br/><code>src/</code>"] -- "commands" --> APP["Desktop shell<br/><code>src-tauri/</code>"]
  APP -- "pictures (npimg://)<br/>progress" --> UI
  APP --> CORE["Engine<br/><code>nanopott-core</code>"]
  CLI["Command line<br/><code>nanopott-cli</code>"] --> CORE
  CORE --> DISK[("Photos, archives,<br/>marks, thumbnails")]
```

## Engine: `crates/nanopott-core`

| Module | Task |
| :-- | :-- |
| `scanner`, `exif_meta` | Find photos and read their camera data |
| `decoder`, `heif`, `mpf` | Decode pictures. HEIC goes through the operating system |
| `dedup` | Find identical files |
| `burst` | Group similar shots and score their sharpness |
| `faces`, `eyes`, `network` | Find faces and shut eyes with [two small models](face-models.md), offline |
| `reflink_copy` | Copy with the cheapest method the drive allows, and undo |
| `proxy` | Small copies, previews and thumbnails |
| `archive/` | Write, check and restore `.npot` files |
| `catalog`, `config` | Marks per folder, and settings |
| `memory` | The shared memory budget |
| `files` | Write files without ever leaving half of one |

### From folder to result

```mermaid
flowchart LR
  A["Folder"] --> B["Scan<br/>read camera data"]
  B --> C["Identical files<br/>size, then partial hash,<br/>then full BLAKE3"]
  C --> D["Similar shots<br/>time and appearance"]
  D --> E["Sharpness of the faces,<br/>or of the middle;<br/>shut eyes lose<br/>best of each group"]
  E --> F["You decide"]
  F --> G["Copy"]
  F --> H["Archive"]
  F --> I["Small copies"]
```

### Copying

| Order | Method | Where it works |
| :-: | :-- | :-- |
| 1 | Reflink: shares the data until one file is edited | APFS, ReFS |
| 2 | Hardlink: two names for one file | NTFS, same drive |
| 3 | Full copy | Everywhere |

**Separate copies** in Settings skips step 2.

### Rules that protect data

- New files get a unique temporary name next to the target and are renamed when complete. A failure or a stop leaves nothing behind.
- Names of existing files are never reused, except when the user chose to replace files in the copy folder.
- Starting a folder over clears the saved marks on disk first and the open session afterwards, so a failed save loses nothing.
- Photos of a group are only compared by scores that were measured in the same way: same picture source, and all by their faces or none.
- A photo with shut eyes only loses to one with open eyes in the same group. No model ever marks a photo as kept or rejected.
- A photo that cannot be decoded completely is never scored, so it cannot win or lose against others.

### Memory

One 21-megapixel photo takes about 85 MB while it is decoded. Decoding waits for its share of a budget of half the free memory, which is measured again while working. A photo larger than the budget is processed alone.

## Desktop shell: `src-tauri`

| Part | Task |
| :-- | :-- |
| `commands/` | What the UI can ask for, one file per topic. Slow work never runs on the window thread |
| `state.rs` | The open folder, saving in the background, stopping running work |
| `images.rs` | Serves pictures to the UI through `npimg://` |
| `launch.rs`, `file_menu.rs` | Opening `.npot` files and the right-click menu |

## UI: `src`

| Part | Task |
| :-- | :-- |
| `photos.ts`, `shortcuts.ts` | Logic without React, easy to test |
| `hooks/` | State and calls to the shell |
| `components/` | What is drawn |
| `i18n/` | Every text in English and Indonesian. A missing translation is a type error |
| `demo.ts` | Sample data for `pnpm dev` in a browser. Not part of a build |

Folders can hold 50,000 photos, so only visible rows are drawn, and a mark changes one photo object instead of all of them.
