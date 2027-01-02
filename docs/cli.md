# Command line

[← Back to the README](../README.md)

Build it with `cargo build --release -p nanopott-cli`. The program is `target/release/nanopott`.

| Command | What it does |
| :-- | :-- |
| [`analyze`](#analyze) | Count photos, duplicates and series |
| [`copy`](#copy-and-probe) | Copy one photo |
| [`probe`](#copy-and-probe) | Show which kinds of copies two folders allow |
| [`export-proxies`](#export-proxies) | Make small copies |
| [`pack`](#pack) | Create an archive |
| [`inspect`](#inspect) | Show what is in an archive |
| [`verify`](#verify) | Check an archive for damage |
| [`extract`](#extract-and-restore) | Restore one photo |
| [`restore`](#extract-and-restore) | Restore all photos |
| [`benchmark`](#benchmark) | Measure speed and savings |

Folders are always read with their subfolders. `nanopott <command> --help` lists every option.

## Exit codes

`export-proxies`, `pack`, `verify` and `restore` end with exit code 1 when a photo could not be read, is damaged, or is missing in the result. The reasons are written to stderr as lines that start with `SKIPPED:` or `FAIL:`. Everything that is intact is still written.

## analyze

```bash
nanopott analyze "D:/Photos/Trip"
nanopott analyze "D:/Photos/Trip" --json
```

| Option | Default | Meaning |
| :-- | --: | :-- |
| `--burst-gap` | 2.5 | Most seconds between two shots of a series |
| `--burst-dhash` | 16 | How different two shots may look, from 0 to 64 |
| `--json` | | Print JSON for other programs |

## copy and probe

```bash
nanopott copy "D:/Photos/Trip/A.jpg" "D:/Selected"
nanopott probe "D:/Photos/Trip" "D:/Selected"
```

`copy` uses the copy settings of the desktop app.

## export-proxies

```bash
nanopott export-proxies "D:/Photos/Trip" "D:/To share" --max-dim 1440 --quality 70
```

Small copies are named like the photo and end in `.proxy.jpg`. Existing files are not replaced.

## pack

```bash
nanopott pack "D:/Photos/Trip" "D:/Archives/trip.npot" --keep-bursts
```

> [!WARNING]
> Without `--keep-bursts`, only the sharpest photo of each series is stored in full quality. The others become small copies.

| Option | Default | Meaning |
| :-- | --: | :-- |
| `--keep-bursts` | | Store every photo in full quality |
| `--drop-rejects` | | Leave out the other photos of a series instead of storing small copies |
| `--proxy-dim` | 1440 | Long side of small copies in pixels |
| `--proxy-quality` | 70 | JPEG quality of small copies |

An existing file is never replaced: `pack` stops with an error instead.

## inspect

```bash
nanopott inspect "D:/Archives/trip.npot" --list
```

`--list` prints every photo with the number that `extract` needs.

## verify

```bash
nanopott verify "D:/Archives/trip.npot"
```

Reads the whole archive, unpacks every photo in memory and compares the hashes.

## extract and restore

```bash
nanopott extract "D:/Archives/trip.npot" 0 "D:/One photo"
nanopott restore "D:/Archives/trip.npot" "D:/Restored" --keepers-only
```

`--keepers-only` skips photos that were stored only as a small copy. Without it, those go to the subfolder `_proxies`.

## benchmark

```bash
nanopott benchmark "D:/Photos/Trip"
```

Packs the folder into a temporary archive, verifies it, prints the times and removes the archive.

## licenses

```bash
nanopott licenses
```

Prints the licences of the face and eye models that are part of the program.
