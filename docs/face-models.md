# Small face and eye models

[← Back to the README](../README.md)

NanoPott used to pick the best photo of a series by the sharpness of the middle 60% of the picture. A blurred face, or one near the edge, could win. Two small models that run offline were tried against this.

- **Faces: in use.** If every photo of a group has a face, the sharpness of the largest face decides. See `faces` in `crates/nanopott-core`.
- **Eyes: in use, as a hint.** If every photo of a group has a face, a photo whose eyes look shut while they are open in another one gets a label and cannot be the best of its group. Eyes that cannot be read are never called shut. See `eyes`.

No model marks a photo as kept or rejected. `crates/nanopott-trial`, which measured all this, is not part of a release.

## Before and after

One person chose the best photo of 75 series (436 photos) without seeing the choice of the app.

| | Middle of the photo | Face | Face and eyes |
| :-- | --: | --: | --: |
| Same choice as the person | 18 of 75 (24%, 95% interval 16-35%) | 20 of 75 (27%, 18-38%) | 21 of 75 (28%, 19-39%) |
| A random choice would have | 30% | 30% | 30% |
| Search, per 100 photos | 3.0 s | 5.3 s | 5.6 s |
| A photo still wins after its face was blurred, 76 series | 4-5% | 0% | |
| Score that is lost when a small face is blurred, 15 photos of runners | 5-7% | 67-91% | |

**The sharpest photo is not the one this person likes best.** Nearly all faces in these series are sharp, so the person chose by expression, eyes and pose. Five ways to measure sharpness, each at three sizes, were compared; none was clearly better than chance. What the face score does is the last two rows: a blurred face no longer wins. The blur was made by a program, because these series have no such mistakes, and those two rows were measured with the same formula in OpenCV, not with the app. One such pair was also checked in the app itself.

## Result

| Question | Answer |
| :-- | :-- |
| Do both models run in pure Rust? | Yes, with `tract` 0.23.12. `ort` was not needed and not tried |
| Are the results right? | Same as OpenCV 5.0 and ONNX Runtime 1.28 on 57 photos: same number of faces, boxes within 0.001 px, eye values within 0.000003 |
| Is the 1024 px picture that the app already scores enough? | Yes, for finding faces, for their sharpness and for reading eyes, on the photos tried |
| Is the eye model good enough? | For a warning, yes, if many readings are averaged. Measured on few people, see below |
| What does it cost? | About 2 s per 100 photos, about 110 MB of memory, and about 16 MB more program size |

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

### Eyes, first try

One judge, the author of the trial, looked at the eye pictures: 28 photos with closed or nearly closed eyes, 389 with open eyes, unclear ones left out. These labels are provisional, and the size of the eye picture was chosen with the same photos, so **expect worse numbers on new photos**.

| Side of the eye picture, as a part of the distance between the eyes | Closed eyes found | False alarms |
| --: | --: | --: |
| 0.6 | 6 of 28 | 13 of 389 |
| 0.8 | 12 of 28 | 12 of 389 |
| **1.1** | **16 of 28** | **3 of 389** |

With the labels of the person who chose the photos, the result is worse: 12 of 40 photos with closed eyes found, and 9 false alarms in 403. Looking down was not always counted as closed.

A photo counts as closed when both eyes are below 0.5. Here the faces were searched at 1024 px. Searching at 640 px places the eyes less exactly: 12 of 27 found and 4 of 368 false alarms, against 16 of 27 and 2 of 368 at 1024 px on the same photos. Wider pictures (1.4 and 1.7) were not better. Averaging with the mirrored eye looked promising and belongs to the stage that adds the warning.

### Eyes, second try

This is how the app reads eyes. The ways were compared with a script in OpenCV and ONNX Runtime; the last row is the code of the app.

**The marks of the person are not a fair measure for lids.** Of the 40 marked photos, 22 show shut lids. The others are half open, narrow, blurred or plainly open. Four photos with plainly shut lids were not marked. So all 442 faces were judged again, without looking at the values of the model: 26 with lids that cover the iris (closed or looking down), 49 unclear, 367 open. The author of the trial did this, not a second person.

**What helped:** instead of one picture per eye, 18 are read and averaged: three sizes (0.9, 1.1 and 1.3 of the distance between the eyes), three heights, and each one mirrored. The mean of both eyes decides instead of the more open eye. Faces are still searched at 640 px, as in the app.

| | Shut eyes found | Open eyes called shut |
| :-- | --: | --: |
| One picture per eye, as before | 9 of 26 | 4 of 367 |
| 18 pictures, averaged | 22 of 26 | 2 of 367 |
| Way of reading and limit chosen on the other folders, tested on the folder left out | 21 of 26 | 3 of 367 |
| The app, 18 pictures | 21 of 26 | 2 of 367 |

The app reads nothing when an eye is cut off by the edge, smaller than 16 px between the eyes, or when the face is seen from the side: 4 of the 442 faces.

**Narrow eyes are a problem.** In 15 photos of runners with two people, the one who squints into the sun was called shut in both of their photos. Comparing within the series avoids this: an eye counts as shut only if it is also clearly less open (by 6 in log odds) than in the best photo of the series. This rule was found on these same photos.

**In the app,** 12 of the photos get the label: 6 with plainly shut lids, 4 unclear ones (smiling or looking down), and 2 with open eyes. None of them is a photo the person chose as the best. 6 of the 8 shut photos that have an open one next to them are found.

**Effect on the best photo: small.** The choice changes in 3 of 75 series. In two of them a photo with shut eyes no longer wins, one change is needless. Of 13 series with shut eyes, 6 have them in every photo, so there is nothing better to choose.

Not tested: glasses, more than a few people (nearly all photos show the same two children), and groups.

### Program size

Windows, everything linked in:

| | Program | Zipped |
| :-- | --: | --: |
| Command line, without models | 8.8 MB | 2.4 MB |
| Command line, with `tract` and both models | 33.6 MB | 10.2 MB |
| The same, `tract` built for size | 24.9 MB | 7.5 MB |
| Desktop app 0.4.0 | 18.8 MB | |
| Desktop app with both models, `tract` built for size | 34.4 MB | |

The models are only 0.28 MB of that; the rest is `tract`. Building it for size is set in `Cargo.toml` and does not slow down the search for faces (87 and 89 ms), because the fast loops are in `tract-linalg`, which is built for speed. Link-time optimisation hardly helped and took 19 minutes. YuNet uses eight kinds of operations, so a small engine of our own could save most of the rest. It would be more code to maintain. Only `network.rs` would have to change.

## Run it again

```bash
cargo run --release -p nanopott-trial -- scan <folder>
cargo run --release -p nanopott-trial -- label-page <folder> --out target/labels
cargo run --release -p nanopott-trial -- compare --labels nanopott-labels.json
```

`label-page` makes a page on which a person chooses the best photo of every series. It does not show what the app would choose. `compare` then tells how often the app agrees, with a 95% interval, and how long the search takes. Photos and labels show real people: keep them out of the repository.

## Not tested

- Real series in which a face is blurred or near the edge.
- Groups in which the largest face is not the same person in every photo.
- macOS: neither speed nor results.
- Sunglasses, headscarves, groups, side faces, and adults in general.
- Computers with little memory. Each search for faces reserves 24 MB of the shared memory budget.
