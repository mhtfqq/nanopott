# User guide

[← Back to the README](../README.md)

- [Start page](#start-page)
- [Choose photos](#choose-photos)
- [Similar shots](#similar-shots)
- [Duplicates](#duplicates)
- [Archive](#archive)
- [Small copies](#small-copies)
- [Start new](#start-new)
- [Settings](#settings)
- [Help and language](#help-and-language)
- [Where NanoPott keeps its data](#where-nanopott-keeps-its-data)

The pictures use sample photos with blurred faces.

## Start page

Open a photo folder, or continue with one of the last five. Marks you made earlier come back by themselves. You can also open an archive from here. The three dots next to a folder take it off the list; the folder, its photos and your marks stay.

![Start page with three steps and a list of earlier folders](images/welcome.webp)

## Choose photos

Look at one photo at a time and decide with the keyboard:

| Key | What it does |
| :-- | :-- |
| `←` `→` | Previous or next photo |
| `↑` `↓` | One row up or down in the grid |
| `K` / `X` | Keep / reject. Press again to remove the mark |
| `U` | Remove the mark |
| `M` | Copy to the copy folder. A photo without a mark is also marked as kept |
| `Ctrl` `Z` | Undo the last copy |

The filters at the bottom show only part of the folder, for example the photos you have not marked yet.

![One large photo with the marks Copied, Kept and Sharpest](images/choose.webp)

Press `Space` to zoom in and move the mouse to look around:

![The same photo enlarged to check the focus](images/zoom.webp)

Press `G` to see many photos at once. Double-click one to open it. The arrow keys move through the grid, and the list follows:

![Grid of photos with their marks](images/grid.webp)

Press `Ctrl` `F` or **Search** to find photos by file name. Separate several names with commas, for example `DCIM12, DCIM13`. Part of a name is enough; a complete name finds only that photo. `Enter` goes to the photos, `Esc` closes the search and stays on the photo you found.

Press `I` or **Info** at the top right to show or hide everything that is known about the photo: the file, the camera and lens, the exposure, and the GPS position if the camera saved one.

**Refresh** (`F5`) reads the folder again when photos were added or removed. Your marks stay. Files that could not be read are reported.

## Similar shots

NanoPott groups photos that were taken right after each other and look alike, then shows which one is sharpest.

![The page before the first search](images/similar-start.webp)

The search first sets identical files aside, then compares the rest. You can stop it at any time.

| While searching | When finished |
| :-: | :-: |
| ![Progress of the search](images/search-running.webp) | ![Result: 4 groups of similar shots](images/search-done.webp) |

The sharpest photo of each group has a crown. If every photo of a group shows a face, the largest face decides. Otherwise it is the middle of the photo. The bar under each photo says which one was used. Faces are found on your computer, without internet.

**Eyes may be closed** appears on a photo when its eyes look shut, or look down, while another photo of the group has them open. Such a photo does not get the crown, even if it is the sharpest. It is only a hint: it can be wrong, misses some closed eyes, and never marks a photo as kept or rejected. When nobody in the group has open eyes, nothing is shown.

NanoPott does not judge expressions or smiles, so look at the group before you decide. Photos that cannot be read completely are never put in a group.

![Groups of similar shots with a sharpness bar under each photo](images/similar.webp)

- **Keep sharpest, reject the rest** decides one group.
- **Copy sharpest, reject the rest** also copies the winner.
- **Keep only the sharpest in every group** decides all groups, after asking you to confirm.
- **Compare the 2 sharpest** puts two photos side by side:

![Two photos side by side](images/compare.webp)

Groups too small or too large? Change the time allowed between shots in [Settings](#settings).

## Duplicates

Only files with exactly the same content are listed, even when their names differ. **Reject the extra copies** marks them. It does not delete them.

![Two pairs of identical files](images/duplicates.webp)

## Archive

An archive is one `.npot` file that is smaller than the photos in it. You only need it to save space.

### Create an archive

![Choosing what goes into the archive, with the expected size](images/archive-create.webp)

| Choice | What is stored |
| :-- | :-- |
| **All photos** | Everything in full quality. Choose this for a backup |
| **Kept photos in full, the rest as small copies** | The rest can be looked at, but not brought back in full size |
| **Kept photos only** | All other photos stay out of the archive |

Identical files are stored once. NanoPott warns you before photos are left out or reduced:

![The second choice, with a warning about 11 photos](images/archive-options.webp)

![The archive is ready](images/archive-ready.webp)

> [!WARNING]
> Keep your originals until you have pressed **Check the archive**, and for good if the archive holds only small copies of them.

### Open an archive

Look inside, check for damage, or save photos back to a folder. If part of an archive is damaged, everything that is intact is still restored and the damaged photos are named.

![An opened archive with its list of photos](images/archive-open.webp)

Every photo can be viewed and saved on its own:

![Viewing one photo of the archive](images/archive-view.webp)

### Extract with a right-click

On Windows, turn on **Extract with a right-click** on this page. Right-click a `.npot` file (in Windows 11 under *Show more options*) and choose **Extract to a folder**. The photos are put in a new folder next to the archive.

<img src="images/extract.webp" alt="The small window after extracting" width="480">

## Small copies

Light JPGs that are quick to send by chat or email. Choose which photos, choose a folder, and press **Start**.

![Choosing photos and a folder](images/small-copies.webp)

![Result: 66.8 MB became 2.3 MB](images/small-copies-done.webp)

**Upload to FotoYu** helps photographers who sell on [FotoYu](https://www.fotoyu.com). It opens their website in a window of its own. Log in there, and NanoPott puts the new photos into the *Photo* box of the upload page; you check them and continue on the page. Next time you are usually still logged in. NanoPott does not read your password or your account.

If the photos cannot be added by themselves (always on macOS), their folder opens with the photos selected and you drag them to the box.

## Start new

Finish with this folder and open another one, or clear the marks and search results of the current folder. Neither changes a photo.

![The two choices of Start new](images/start-new.webp)

## Settings

![Settings](images/settings.webp)

**How should photos be copied?**

| Choice | What happens |
| :-- | :-- |
| **Automatic** | The fastest way the drive allows. On the same NTFS drive this is a hardlink: editing the copy also changes the original |
| **Separate copies** | Never linked. Choose this if you edit the photos in the copy folder |
| **Always write a full copy** | The simplest way. Slower and uses the most space |

Under **More settings** you can change what happens when a name is already taken, the time between similar shots, and the size and quality of small copies.

**Update** asks GitHub for the newest version when you press **Check for updates**, and opens the download page if there is one. NanoPott never checks by itself and does not install anything.

**Clear cookies** logs you out of FotoYu, and of the Google or Apple account you used to log in there. It also closes the FotoYu window.

## Help and language

Help explains the four pages and lists all shortcuts. The **ID / EN** button switches the language. On the first start NanoPott follows your system.

| Help | Indonesian |
| :-: | :-: |
| ![Help](images/help.webp) | ![The app in Indonesian](images/indonesian.webp) |

## Where NanoPott keeps its data

Settings, marks and thumbnails are stored in your user profile, never next to your photos. Set the environment variable `NANOPOTT_DATA_DIR` to use a folder of your choice.
