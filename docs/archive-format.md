# Archive format

[← Back to the README](../README.md)

A `.npot` file holds the photos one after another, then a compressed list of them, then a footer that says where the list starts. The list is at the end so that an archive can be written in one go without knowing the sizes in advance.

```mermaid
flowchart LR
  A["Header<br/>8 bytes"] --- B["Photos<br/>one after another"] --- C["List<br/>JSON, Zstandard"] --- D["Footer<br/>20 bytes"]
```

| Part | Content |
| :-- | :-- |
| Header | `NPOT` followed by the bytes `01 00 00 00` |
| Photos | The stored data of each photo, without gaps |
| List | JSON compressed with Zstandard |
| Footer | Position of the list (`u64`), its length (`u64`), then `TONP`. Numbers are little-endian |

## How a photo is stored

| `role` | `codec` | Meaning |
| :-- | :-- | :-- |
| `keeper_lossless` | `lepton_v1` | JPEG, recompressed without loss. Comes back bit for bit |
| `keeper_raw` | `raw_pass_through` | The original bytes: HEIC photos, and JPEGs that Lepton cannot store |
| `reject_proxy` | `proxy_jpeg_v1` | Small copy only. The full size is not in the archive |
| `duplicate_ref` | as the first copy | Points to data that is already stored |

## The list

The list has a `format_version` (now 1), totals, and one entry per photo:

| Field | Meaning |
| :-- | :-- |
| `rel_path`, `file_name`, `format` | Where the photo was and what it is |
| `role`, `codec` | See above |
| `original_size`, `original_blake3` | Size and hash of the original file |
| `blob_offset`, `blob_size`, `blob_blake3` | Position, size and hash of the stored data |
| `captured_ms` | When the photo was taken, if known |
| `deduplicated` | Whether the data belongs to an earlier entry |

## Checks when reading

- Both markers must be present, and every position must lie inside the file.
- A list with a newer `format_version` is refused instead of misread.
- The stored data must match `blob_blake3`. For photos in full quality, the result must also match `original_blake3`.
- Paths in the list cannot leave the folder that photos are restored to.

Version 1 stays readable. A test opens an archive that was made by the first version of NanoPott ([`version-1.npot`](../crates/nanopott-core/tests/data/version-1.npot)).
