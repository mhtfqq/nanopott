<p align="center">
  <img src="docs/images/banner.webp" alt="NanoPott: pick the best photos of a shoot, copy them, and store the rest in less space" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-f59e0b?style=flat-square" alt="License: MIT">
  <img src="https://img.shields.io/badge/Rust-2024_edition-f59e0b?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024 edition">
  <img src="https://img.shields.io/badge/Tauri-2-f59e0b?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/React-19-f59e0b?style=flat-square&logo=react&logoColor=white" alt="React 19">
  <img src="https://img.shields.io/badge/Windows-10%2B-f59e0b?style=flat-square" alt="Windows 10 or newer">
  <img src="https://img.shields.io/badge/macOS-11%2B-f59e0b?style=flat-square" alt="macOS 11 or newer">
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="docs/user-guide.md">User guide</a> ·
  <a href="docs/cli.md">Command line</a> ·
  <a href="docs/architecture.md">Architecture</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

NanoPott is a desktop app for photographers who come home with hundreds of nearly identical shots. It shows you which photo of each series is the sharpest, lets you keep or reject with one key, and copies your selection to another folder. Everything happens on your own computer (only *Upload to FotoYu* and *Check for updates* go online, when you press them), and **your original photos are never deleted**.

It opens `JPG`, `JPEG`, `HEIC`, `HEIF` and `HIF` files, and speaks English and Indonesian.

## Features

### Choose with the keyboard

Step through a folder with the arrow keys. `K` keeps, `X` rejects, `M` copies the photo to your copy folder. Marks are saved as you go and are still there next time.

![The main page: one large photo with its marks, and a filmstrip below](docs/images/choose.webp)

### Find the sharpest of every series

Shots taken right after each other are grouped and scored for sharpness. In photos of people it is the face that counts, not the background, and shots with eyes that [may be closed](docs/user-guide.md#similar-shots) get a label. Faces are found offline. Keep the best of every group with one click, or compare the two sharpest side by side.

![Groups of similar shots; the sharpest photo of each has a crown](docs/images/similar.webp)

### More in the box

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/compare.webp" alt="Two photos side by side with their sharpness"><br>
      <b>Compare</b><br>The two sharpest shots next to each other, with zoom.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/duplicates.webp" alt="List of identical files"><br>
      <b>Duplicates</b><br>Files with exactly the same content, whatever their names.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/images/archive-create.webp" alt="Creating an archive, with the expected size"><br>
      <b>Archive</b><br>One smaller <code>.npot</code> file from which full-quality photos come back bit for bit.
    </td>
    <td valign="top">
      <img src="docs/images/small-copies.webp" alt="Making small copies for sharing"><br>
      <b>Small copies</b><br>Light JPGs for chat and email: all photos, or only the best.
    </td>
  </tr>
</table>

The [user guide](docs/user-guide.md) shows every page of the app.

## Your photos are safe

- Originals are only read. Rejecting a photo sets a mark and nothing else.
- A new archive, a restored photo or a small copy never replaces an existing file.
- Every photo in an archive is checked against its BLAKE3 hash when it is verified or restored.
- Undo removes a copy only if it is unchanged and the original is still there.

> [!IMPORTANT]
> On the same NTFS drive, a copy made with `M` is normally a **hardlink**: it takes no extra space, but editing it also changes the original. If you edit photos in the copy folder, choose **Separate copies** in Settings.

## Get started

Download NanoPott from the [latest release](https://github.com/mhtfqq/nanopott/releases/latest).

### Windows

Unpack `NanoPott-…-windows-x64.zip` and start `NanoPott.exe`. There is nothing to install.

You need 64-bit Windows 10 or newer. HEIC photos also need *HEIF Image Extensions* and *HEVC Video Extensions* from the Microsoft Store. The program is not signed, so Windows may show a SmartScreen warning the first time.

### macOS

Open `NanoPott-…-macos-universal.dmg` and drag NanoPott to Applications. It is built for Apple silicon and Intel, macOS 11 or newer.

The app is not notarized by Apple, so macOS blocks it the first time. Try to open it once, then go to **System Settings > Privacy & Security** and choose **Open Anyway**. On older versions, right-click the app and choose **Open**.

> [!NOTE]
> The macOS version is new. An automatic test on Apple silicon opens a folder, shows a photo and marks it, but nobody has used the app on a Mac for real work yet. Please [report](https://github.com/mhtfqq/nanopott/issues) what does not work.

### Build from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22 or newer, and [pnpm](https://pnpm.io).

In the folder of this repository:

```bash
pnpm install
pnpm tauri build --no-bundle
```

The app is then in `target/release`. Use `pnpm tauri build` to make an installer as well.

## Keyboard shortcuts

| Key | What it does |
| :-- | :-- |
| `←` `→` | Previous or next photo |
| `K` | Keep |
| `X` | Reject |
| `U` | Remove the mark |
| `M` | Copy to the copy folder |
| `Ctrl` `Z` | Undo the last copy |
| `Space` | Zoom in to check the focus |
| `G` | Show many photos at once |
| `F5` | Read the folder again |
| `1` to `4` | Switch page |

## Speed

Measured on a 2017 laptop (Intel Core i7-7700HQ) with 15 photos of 21 megapixels from a Sony A7C, 71.5 MB in total:

| Step | Time |
| :-- | --: |
| Find series, faces and shut eyes, and score sharpness | 0.6 s |
| Make 15 small copies | 0.2 s |
| Pack an archive, including a test that every photo can be restored | 2.6 s |
| Verify the archive | 1.0 s |

That archive kept the sharpest photo of each series in full quality and the others as small copies: 71.5 MB became 18.5 MB. With every photo in full quality, the same folder becomes 55.7 MB. Measure your own photos with [`nanopott benchmark`](docs/cli.md#benchmark).

## Command line

The same engine is available as a command-line tool for scripts. Download `nanopott-cli-…` for your system from the [latest release](https://github.com/mhtfqq/nanopott/releases/latest), or build it with `cargo build --release -p nanopott-cli`.

```bash
nanopott analyze "D:/Photos/Trip"
nanopott pack "D:/Photos/Trip" "D:/Archives/trip.npot" --keep-bursts
nanopott verify "D:/Archives/trip.npot"
```

See the [command-line reference](docs/cli.md) for all commands and exit codes.

## Documentation

| Page | What is in it |
| :-- | :-- |
| [User guide](docs/user-guide.md) | Every page of the app, with pictures |
| [Command line](docs/cli.md) | All commands, options and exit codes |
| [Architecture](docs/architecture.md) | How the code is organised and why |
| [Archive format](docs/archive-format.md) | The layout of a `.npot` file |
| [Contributing](CONTRIBUTING.md) | Development setup, checks and rules |

## License

[MIT](LICENSE)
