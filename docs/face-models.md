# Trial: small face and eye models

[← Back to the README](../README.md)

NanoPott picks the best photo of a series by the sharpness of the middle 60% of the picture. A blurred face, or one near the edge, can win. This trial asks whether two small models that run offline can help. **Nothing in the app uses them yet.**

The code is in `crates/nanopott-trial`, which is not part of a release.

## Result

| Question | Answer |
| :-- | :-- |
| Do both models run in pure Rust? | Yes, with `tract` 0.23.12. `ort` was not needed and not tried |
| Are the results right? | Same as OpenCV 5.0 and ONNX Runtime 1.28 on 57 photos: same number of faces, boxes within 0.001 px, eye values within 0.000003 |
| Is the 1024 px picture that the app already scores enough? | Yes for finding faces and reading eyes on the photos tried. Not measured yet for the sharpness of a face |
| Is the eye model good enough? | For a warning, perhaps. It misses many closed eyes, see below |
| What does it cost? | About 2 s per 100 photos, about 110 MB of memory, and 25 MB more program size |

## Models

| | Faces and eye positions | Open or closed eyes |
| :-- | :-- | :-- |
| Name | YuNet, `face_detection_yunet_2023mar.onnx` | open-closed-eye-0001 |
| Source | [OpenCV on Hugging Face](https://huggingface.co/opencv/face_detection_yunet) | [Open Model Zoo](https://github.com/openvinotoolkit/open_model_zoo/tree/master/models/public/open-closed-eye-0001), downloaded from [this copy](https://huggingface.co/bukuroo/GazeDetector-ONNX) |
| Licence | MIT | Apache-2.0 |
| Size | 232,589 bytes | 46,164 bytes |
| SHA-256 | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` | `4daa100034482525a26c9afb9297c16580a531189e66e3d2b2ac7d32becfd593` |
| Input | Blue, green, red from 0 to 255. Sides are multiples of 32, filled with black | 32 × 32, blue, green, red, `(value - 127) / 255` |
| Output | Boxes, five points and scores at strides 8, 16 and 32 | Two values that add up to 1 |

- The SHA-384 of the eye model is the one in `model.yml` of the Open Model Zoo, so the copy is the original.
- The documentation of the eye model says its output is "open, closed". That is wrong: the second value means open. The demo program of the Open Model Zoo and real photos agree on this.
- YuNet was saved for 640 × 640 pixels. `tract` accepts other sizes when it ignores the sizes stored in the file.
- The licences cover the models. The eye model was trained on the MRL Eye Dataset, which contains infrared pictures. No clear licence for that dataset was found.

## Measurements

Windows 11, 8 threads, release build, 469 photos of 10 to 24 megapixels in four folders. They mostly show close portraits of a few children, so **they say little about other kinds of photos**.

### Faces

| Longest side | Photos with a face | Time per photo, one thread |
| --: | --: | --: |
| 640 px | 451 | 82 ms |
| 1024 px | 449 | 214 ms |

At 640 px, the 18 photos without a result show objects or the back of a head. Two very close portraits were only found at 640 px. In 15 more photos of runners, whose faces are 65 to 105 px high in a 1024 px picture, all were found at 640 px too.

Finding faces at 640 px and reading the eyes took the whole run from 6.6 to 8.6 s per 100 photos. For comparison, the search of the app alone takes 3.2 s per 100 for the same photos once the system has them in memory.

Memory grew from 51 to about 155 MB with 8 threads for pictures of 1024 px, and to about 335 MB when faces were searched at 1024 px.

### Eyes

One judge, the author of the trial, looked at the eye pictures: 28 photos with closed or nearly closed eyes, 389 with open eyes, unclear ones left out. These labels are provisional, and the size of the eye picture was chosen with the same photos, so **expect worse numbers on new photos**.

| Side of the eye picture, as a part of the distance between the eyes | Closed eyes found | False alarms |
| --: | --: | --: |
| 0.6 | 6 of 28 | 13 of 389 |
| 0.8 | 12 of 28 | 12 of 389 |
| **1.1** | **16 of 28** | **3 of 389** |

A photo counts as closed when both eyes are below 0.5. Here the faces were searched at 1024 px. Searching at 640 px places the eyes less exactly: 12 of 27 found and 4 of 368 false alarms, against 16 of 27 and 2 of 368 at 1024 px on the same photos. Wider pictures (1.4 and 1.7) were not better. Averaging with the mirrored eye looked promising and belongs to the stage that adds the warning.

### Program size

Command line for Windows with everything linked in:

| | Program | Zipped |
| :-- | --: | --: |
| Without models | 8.8 MB | 2.4 MB |
| With `tract` and both models | 33.6 MB | 10.2 MB |
| Without models, link-time optimisation | 5.2 MB | 1.9 MB |
| With `tract` and both models, link-time optimisation | 31.2 MB | 10.7 MB |

The models are only 0.28 MB of that; the rest is `tract`. Link-time optimisation does not help and needed 19 minutes to build. YuNet uses eight kinds of operations, so a small engine of our own is possible. It would be more code to maintain. Only `network.rs` would have to change.

## Run it again

```bash
cargo run --release -p nanopott-trial -- scan <folder>
cargo run --release -p nanopott-trial -- label-page <folder> --out target/labels
cargo run --release -p nanopott-trial -- compare --labels nanopott-labels.json
```

`label-page` makes a page on which a person chooses the best photo of every series. It does not show what the app would choose. `compare` then tells how often the app agrees, with a 95% interval, and how long the search takes. Photos and labels show real people: keep them out of the repository.

## Not tested

- The choice of the app against the choice of a person: the labels do not exist yet.
- macOS: neither speed nor results.
- Sunglasses, headscarves, groups, side faces, and adults in general.
- Whether the memory limit of the app holds. The trial does not count the memory of the models.
