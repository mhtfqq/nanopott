// Every text of the UI in English and Indonesian. `id` must have the same shape as `en`, so a
// missing translation is a type error.
import { useSyncExternalStore } from "react";
import type { PhotoChoice } from "./types";

export type Language = "en" | "id";

const num = (n: number) => n.toLocaleString(locale());
const photosEn = (n: number) => `${num(n)} ${n === 1 ? "photo" : "photos"}`;
const fotoId = (n: number) => `${num(n)} foto`;

const en = {
  common: {
    cancel: "Cancel",
    save: "Save",
    close: "Close",
    browse: "Browse…",
    photos: photosEn,
    stop: "Stop",
    working: "Working…",
  },
  marks: {
    keep: "Keep",
    kept: "Kept",
    reject: "Reject",
    rejected: "Rejected",
    copy: "Copy",
    copied: "Copied",
    keepHint: "Mark as a good photo (K)",
    rejectHint: "Mark as not needed (X). The file is not deleted.",
    sharpest: "Sharpest",
    similarGroup: (id: number) => `Similar group ${id}`,
    duplicate: "Duplicate",
  },
  top: {
    startNew: "Start new",
    startNewHint: "Finish with this folder and begin with a clean page",
    openFolder: "Open photo folder",
    changeFolder: (path: string) => `Photos from ${path}\nClick to open another folder`,
    refresh: "Refresh",
    refreshHint: "Read the folder again to find new or removed photos. Your marks stay. (F5)",
    copyTo: "Copy to:",
    chooseCopyFolder: "Choose copy folder",
    copyFolderHint: (path: string) => `Photos you copy go to ${path}\nClick to choose another folder`,
    noCopyFolderHint: "Choose where the photos you copy (M) should go",
    tabs: {
      cull: "Choose photos",
      bursts: "Similar shots",
      duplicates: "Duplicates",
      archive: "Archive",
    },
    help: "Help",
    settings: "Settings",
    language: "Language",
  },
  welcome: {
    title: "Pick your best photos",
    text: "Look through a folder of photos, mark the good ones and copy them to another folder.",
    steps: ["Open a photo folder", "Mark each photo: keep or reject", "Copy the good ones"],
    safe: "NanoPott never deletes your original photos.",
    open: "Open photo folder",
    opening: "Reading photos…",
    recent: "Continue earlier work",
    openArchive: "Open an archive (.npot)",
  },
  startNew: {
    title: "Start new",
    other: "Open another folder",
    otherText: (folder: string) =>
      `Back to the start page. Your marks in ${folder} stay saved, so you can continue later.`,
    again: "Start this folder over",
    againText: (folder: string) =>
      `Clears all marks and search results of ${folder}, as if you open it for the first time.`,
    note: "In both cases you choose a new copy folder. Your photos and the copies you made are not changed.",
    confirmTitle: (folder: string) => `Start ${folder} over?`,
    warning: (marked: number) =>
      marked > 0
        ? `The marks on ${photosEn(marked)} and the search results will be cleared. This cannot be undone.`
        : "The search results of this folder will be cleared. No photo has a mark yet.",
    safe: "Your photos and the copies you made are not changed.",
    back: "Back",
    confirm: "Yes, start over",
  },
  help: {
    title: "How NanoPott works",
    steps: [
      ["Choose photos", "Go through the photos with the arrow keys. Press K to keep or X to reject. Press M to copy a photo to your copy folder."],
      ["Similar shots", "Photos taken in quick succession are put in groups, and the sharpest one is marked with a crown."],
      ["Duplicates", "Finds files that are exactly the same, even when the names differ."],
      ["Archive", "Packs all photos into one smaller file for storage. You only need this if you want to save space."],
    ] as [string, string][],
    safe: "Rejecting a photo only marks it. NanoPott never deletes your original photos.",
    shortcuts: "Keyboard shortcuts",
    keys: [
      ["← →", "Previous / next photo"],
      ["K", "Keep"],
      ["X", "Reject"],
      ["U", "Remove the mark"],
      ["M", "Copy to the copy folder"],
      ["Ctrl+Z", "Undo the last copy"],
      ["Space", "Actual size, to check the focus"],
      ["G", "Show many photos at once"],
      ["F5", "Refresh the folder"],
      ["1 – 4", "Switch page"],
    ] as [string, string][],
  },
  viewer: {
    of: (i: number, total: number) => `${num(i)} of ${num(total)}`,
    empty: "No photos here. Choose another filter below.",
    broken: "This photo cannot be displayed. The file may be damaged or moved.",
    brokenHeif:
      "This photo cannot be displayed. HEIC photos need the HEIF and HEVC extensions from the Microsoft Store.",
    previous: "Previous photo",
    next: "Next photo",
    copy: "Copy to folder",
    copyAgain: "Copy again",
    actualSize: "Zoom in",
    fit: "Fit to window",
    space: "Space",
  },
  footer: {
    show: "Show:",
    all: "All",
    unreviewed: "Not marked",
    kept: "Kept",
    rejected: "Rejected",
    copied: "Copied",
    bursts: "Similar",
    duplicates: "Duplicates",
    undo: "Undo copy",
    undoHint: "Undo the last copy (Ctrl+Z)",
    grid: "Many photos",
    single: "One photo",
  },
  bursts: {
    title: "Similar shots",
    text: "Photos taken in quick succession, with the sharpest one in each group marked.",
    find: "Find similar shots",
    findAgain: "Search again",
    emptyTitle: "Find the best of each series",
    emptyText:
      "NanoPott groups photos that were taken right after each other and look alike, then shows which one is sharpest.",
    noneTitle: "No similar shots found",
    noneText: "You can allow more time between shots in Settings.",
    summary: (groups: number) => `${num(groups)} ${groups === 1 ? "group" : "groups"}`,
    keepAll: "Keep only the sharpest in every group",
    keepAllConfirm: (n: number) => `Yes, change the marks of ${photosEn(n)}`,
    group: (id: number) => `Group ${id}`,
    compare: "Compare the 2 sharpest",
    keepBest: "Keep sharpest, reject the rest",
    copyBest: "Copy sharpest, reject the rest",
    copyBestHint: "Keep and copy the sharpest photo, and reject the rest of this group",
    sharpness: "Sharpness",
    overexposed: "Too bright",
    overexposedHint: (pct: string) => `${pct}% of the photo is completely white`,
    compareTitle: (id: number) => `Compare: group ${id}`,
  },
  search: {
    running: {
      duplicates: "Looking for duplicates",
      similar: "Looking for similar shots",
    } as Record<"duplicates" | "similar", string>,
    done: "Search finished",
    stopped: "Search stopped",
    failed: "The search did not work",
    intro: (n: number) => `Checking ${photosEn(n)}. Your photos are only read, never changed.`,
    step: {
      duplicates: "Find identical files",
      similar: "Compare similar shots and their sharpness",
    } as Record<"duplicates" | "similar", string>,
    stepText: {
      duplicates: "Files with the same size are compared completely.",
      similar: "Photos taken right after each other are compared.",
    } as Record<"duplicates" | "similar", string>,
    timeLeft: (seconds: number) =>
      seconds < 60
        ? `About ${num(seconds)} ${seconds === 1 ? "second" : "seconds"} left`
        : `About ${num(Math.ceil(seconds / 60))} ${seconds === 60 ? "minute" : "minutes"} left`,
    foundSimilar: (groups: number, n: number) =>
      groups
        ? `${num(groups)} ${groups === 1 ? "group" : "groups"} of similar shots found, ${photosEn(n)} in total.`
        : "No similar shots found.",
    foundDuplicates: (n: number, size: string) =>
      n
        ? `${num(n)} extra ${n === 1 ? "copy" : "copies"} found, using ${size}.`
        : "No duplicates found. Every photo is unique.",
    copiesLeftOut: (n: number) =>
      `${num(n)} extra ${n === 1 ? "copy" : "copies"} of the same file were left out. You can see them under Duplicates.`,
    nextStep: {
      duplicates: "Nothing was deleted or marked. You decide what happens to the extra copies.",
      similar: "The sharpest photo of each group is marked. You decide which ones to keep.",
    } as Record<"duplicates" | "similar", string>,
    showResults: "Show results",
    stoppedText: "No photo was changed. You can search again at any time.",
  },
  duplicates: {
    title: "Duplicates",
    text: "Files that are exactly the same, even when their names differ.",
    find: "Find duplicates",
    findAgain: "Search again",
    emptyTitle: "Find photos you have twice",
    emptyText: "Only files with exactly the same content are listed, so nothing similar is mixed in.",
    noneTitle: "No duplicates",
    noneText: "Every photo in this folder is unique.",
    summary: (n: number, size: string) => `${num(n)} extra ${n === 1 ? "copy" : "copies"}, ${size}`,
    rejectAll: "Reject the extra copies",
    same: (n: number) => `${num(n)} identical files`,
    each: (size: string) => `${size} each`,
    first: "First file",
    extra: "Extra copy",
  },
  archive: {
    modes: {
      create: ["Create an archive", "Store photos in one smaller file"],
      open: ["Open an archive", "Look inside or get photos back"],
      small: ["Make small copies", "Light JPGs for sharing"],
    } as Record<"create" | "open" | "small", [string, string]>,
    needPhotosTitle: "Open a photo folder first",
    needPhotosText: "NanoPott needs to know which photos to use.",
    create: {
      title: "Store your photos in one smaller file",
      text: "Good for backup and storage. Your original photos are not changed or deleted.",
      now: "Now",
      after: "Archive, about",
      saves: (size: string, pct: string) => `Saves about ${size} (${pct}%)`,
      inside: "What goes into the archive",
      full: "Full quality",
      small: "Small copy only",
      left: "Left out",
      duplicates: "Duplicates (stored once)",
      question: "Which photos do you want to store?",
      all: "All photos",
      allText: "Everything in full quality. Choose this for a backup.",
      smallRest: "Kept photos in full, the rest as small copies",
      smallRestText: "The rest can be looked at, but not brought back in full size.",
      keptOnly: "Kept photos only",
      keptOnlyText: "All other photos stay out of the archive.",
      warnLeftOut: (n: number) =>
        `${photosEn(n)} will NOT be in this archive. If you delete the originals, they are gone.`,
      warnSmall: (n: number) =>
        `${photosEn(n)} will only be in the archive as a small copy. Keep the originals if you need them in full size.`,
      nothing: "You have not kept any photo yet, so the archive would be empty.",
      doneLeftOut: (n: number) => `${photosEn(n)} not in this archive. Do not delete the originals.`,
      doneSmall: (n: number) =>
        `${photosEn(n)} stored only as a small copy. Keep the originals if you need them in full size.`,
      recommended: "Recommended",
      button: "Create archive…",
      doneTitle: "Your archive is ready",
      doneText: (from: string, to: string, pct: string) => `${from} became ${to}, ${pct}% smaller.`,
      check: "Check the archive",
      look: "Look inside",
      another: "Create another one",
      keepOriginals: "Keep your original photos until you have checked the archive.",
    },
    open: {
      title: "Open an archive",
      text: "Choose a .npot file to look at its photos, check it or get the photos back.",
      button: "Choose archive file…",
      other: "Choose another file…",
      contains: (n: number, size: string) => `${photosEn(n)}, ${size}`,
      split: (full: number, small: number) =>
        `${num(full)} in full quality, ${num(small)} only as a small copy`,
      allFull: "All in full quality",
      getBack: "Get the photos back",
      getBackText: "Choose a folder and the photos are saved there as normal files.",
      which: "Which photos?",
      everything: (n: number) => `All ${photosEn(n)}`,
      onlyFull: (n: number) => `Only full quality (${num(n)})`,
      restore: "Save photos to a folder…",
      menuTitle: "Extract with a right-click",
      menuText:
        "Right-click a .npot file in Windows and choose Extract. The photos are put in a new folder next to it.",
      menuTextWin11: "In Windows 11 it is under Show more options.",
      menuLabel: "Extract to a folder",
      menuOn: "Turn on",
      menuOff: "Turn off",
      checkTitle: "Check for damage",
      checkText: "Reads the whole archive and makes sure every photo can be opened.",
      check: "Check now",
      ok: (n: number) => `The archive is fine. All ${photosEn(n)} can be read.`,
      damaged: (bad: number) => `${photosEn(bad)} in this archive ${bad === 1 ? "is" : "are"} damaged.`,
      restored: (n: number) => `${photosEn(n)} saved to:`,
      restoredSmall: (n: number) => `${num(n)} of them only as a small copy.`,
      list: "Photos in this archive",
      search: "Search by name…",
      nothing: "No photo with that name.",
      more: (n: number) => `Showing the first ${num(n)}. Search by name to find the others.`,
      view: "View",
      saveOne: "Save…",
      full: "Full quality",
      small: "Small copy",
      duplicate: "Duplicate",
    },
    small: {
      title: "Make small copies",
      text: (px: number) =>
        `Makes light JPGs (${px} pixels on the long side) that are quick to send by chat or email. Your original photos are not changed.`,
      which: "Which photos?",
      choices: {
        all: {
          label: "All photos",
          text: "everything in this folder, without exception",
          none: "There are no photos in this folder.",
        },
        kept: {
          label: "Photos you kept",
          text: "the ones you marked with Keep",
          none: "You have not marked any photo with Keep yet.",
        },
        best_similar: {
          label: "Best of the similar shots",
          text: "the sharpest one of each group",
          none: "No groups yet. Search in the Similar shots tab first.",
        },
        best_duplicates: {
          label: "Best of the duplicates",
          text: "one of each group of identical files",
          none: "No groups yet. Search in the Duplicates tab first.",
        },
      } as Record<PhotoChoice, { label: string; text: string; none: string }>,
      folder: "Save to",
      noFolder: "No folder chosen yet",
      pick: "Choose folder…",
      change: "Change folder…",
      sameFolder:
        "This is the folder of your original photos. The copies will be mixed with the originals and show up as extra photos after a refresh. A different folder is better.",
      start: "Start",
      startHint: "Choose a folder first.",
      dialogTitle: {
        running: "Making small copies",
        done: "Small copies are ready",
        stopped: "Stopped",
        failed: "Making small copies did not work",
      } as Record<"running" | "done" | "stopped" | "failed", string>,
      working: "Making small copies…",
      done: (n: number) => `${photosEn(n)} made. Your original photos are not changed.`,
      failed: (n: number) => `${photosEn(n)} could not be read or saved.`,
      stopped: "Copies that were already made are still in the folder.",
      rowPhotos: "Photos",
      rowPixels: "Picture size",
      rowSize: "File size",
      rowNames: "File names",
      rowFolder: "Saved in",
      pixels: (px: number) => `Up to ${px} pixels on the long side`,
      sizeChange: (from: string, to: string) => `${from} became ${to}`,
      names: "Same name, ending in .proxy.jpg",
      showFolder: "Open folder",
    },
  },
  settings: {
    title: "Settings",
    copyFolder: "Copy folder",
    copyFolderText: "Photos you copy with M go here.",
    notChosen: "Not chosen yet",
    subfolders: "Also open photos in subfolders",
    subfoldersText: "Takes effect the next time a folder is opened or refreshed.",
    method: "How should photos be copied?",
    methods: {
      auto_reflink_hardlink_copy: [
        "Automatic",
        "Fastest and saves space. On the same drive the copy can be linked to the original: if you edit one, the other changes too.",
      ],
      reflink_then_copy: [
        "Separate copies",
        "Copies are never linked. Choose this if you edit the photos in the copy folder.",
      ],
      always_copy: ["Always write a full copy", "The simplest way. Slower and uses the most space."],
    } as Record<string, [string, string]>,
    linked: "With your folders, copies are linked to the originals. Editing one also changes the other.",
    notLinked: "With your folders, copies are separate files. You can edit them safely.",
    advanced: "More settings",
    collision: "When the copy folder already has a file with that name",
    collisions: {
      skip_if_identical_else_rename: "Skip the same photo, rename a different one",
      always_rename: "Always keep both, with a new name",
      overwrite: "Replace the existing file",
    } as Record<string, string>,
    gap: (s: string) => `Similar shots: at most ${s} seconds apart`,
    smallSize: (px: number) => `Small copies: ${px} pixels on the long side`,
    smallQuality: (q: number) => `Small copies: quality ${q} of 100`,
    prepare: "Prepare all thumbnails now",
    prepareText: "Makes scrolling smoother in very large folders.",
  },
  extract: {
    working: "Extracting photos…",
    failed: "This archive could not be extracted.",
    done: (n: number) => `${photosEn(n)} extracted.`,
    small: (n: number) =>
      `${num(n)} of them only as a small copy, in the folder "_proxies". The archive has no full-size version of these.`,
  },
  progress: {
    proxy: "Making small copies",
    warm_cache: "Preparing thumbnails",
    pack: "Creating the archive",
    verify: "Checking the archive",
    restore: "Saving photos",
  } as Record<string, string>,
  tasks: {
    open: "Opening the folder",
    close: "Closing the folder",
    startOver: "Starting over",
    refresh: "Refreshing",
    marks: "Changing the marks",
    copy: "Copying",
    undo: "Undo",
    thumbs: "Preparing thumbnails",
    pack: "Creating the archive",
    openArchive: "Opening the archive",
    check: "Checking the archive",
    restore: "Saving photos",
    settings: "Saving the settings",
    folder: "Choosing the folder",
  },
  toast: {
    stopped: (task: string) => `${task}: stopped`,
    failed: (task: string, why: string) => `${task} did not work: ${why}`,
    stopping: "Stopping…",
    noPhotos: (dir: string) => `No JPG or HEIC photos in ${dir}`,
    opened: (n: number, size: string) => `${photosEn(n)} opened (${size})`,
    restoredMarks: "Your earlier marks are back.",
    startedOver: (n: number) => `Started over with ${photosEn(n)}`,
    refreshed: (added: number, removed: number) =>
      added || removed
        ? `Folder refreshed: ${num(added)} new, ${num(removed)} no longer there`
        : "Folder refreshed: nothing has changed",
    copyFolderSaved: (dir: string) => `Copies will go to ${dir}`,
    copied: (name: string) => `${name} copied`,
    linked: (name: string) => `${name} copied (linked to the original)`,
    already: (name: string) => `${name} was already in the copy folder`,
    undone: (name: string) => `Copy of ${name} removed`,
    undoKept: (name: string) =>
      `${name} was not removed: it was there before, was edited, or is the only copy left`,
    marked: (n: number) => `Marks changed for ${photosEn(n)}`,
    groupDone: "Sharpest photo kept, the rest rejected",
    groupCopied: "Sharpest photo copied, the rest rejected",
    thumbs: (n: number) => `Thumbnails ready for ${photosEn(n)}`,
    archiveReady: "Archive ready",
    savedOne: (name: string) => `${name} saved`,
    savedOneSmall: (name: string) => `${name} saved (small copy)`,
    settingsSaved: "Settings saved",
  },
  dialogs: {
    photos: "Choose the folder with your photos",
    copy: "Choose the folder for your copies",
    small: "Choose a folder for the small copies",
    restore: "Choose a folder for the photos",
    openArchive: "Choose an archive (.npot)",
    saveArchive: "Save the archive as",
  },
  noDate: "No date",
};

export type Text = typeof en;

const id: Text = {
  common: {
    cancel: "Batal",
    save: "Simpan",
    close: "Tutup",
    browse: "Pilih…",
    photos: fotoId,
    stop: "Hentikan",
    working: "Sedang diproses…",
  },
  marks: {
    keep: "Pilih",
    kept: "Dipilih",
    reject: "Tolak",
    rejected: "Ditolak",
    copy: "Salin",
    copied: "Disalin",
    keepHint: "Tandai sebagai foto bagus (K)",
    rejectHint: "Tandai tidak dipakai (X). Filenya tidak dihapus.",
    sharpest: "Paling tajam",
    similarGroup: (n) => `Kelompok mirip ${n}`,
    duplicate: "Kembar",
  },
  top: {
    startNew: "Mulai baru",
    startNewHint: "Selesai dengan folder ini dan mulai dari halaman bersih",
    openFolder: "Buka folder foto",
    changeFolder: (path) => `Foto dari ${path}\nKlik untuk membuka folder lain`,
    refresh: "Refresh",
    refreshHint:
      "Baca ulang folder untuk menemukan foto baru atau yang sudah hilang. Tanda Anda tetap ada. (F5)",
    copyTo: "Salin ke:",
    chooseCopyFolder: "Pilih folder salinan",
    copyFolderHint: (path) => `Foto yang disalin masuk ke ${path}\nKlik untuk memilih folder lain`,
    noCopyFolderHint: "Pilih tempat menyimpan foto yang Anda salin (M)",
    tabs: {
      cull: "Pilih foto",
      bursts: "Foto mirip",
      duplicates: "Foto kembar",
      archive: "Arsip",
    },
    help: "Bantuan",
    settings: "Pengaturan",
    language: "Bahasa",
  },
  welcome: {
    title: "Pilih foto terbaik Anda",
    text: "Lihat foto di dalam folder, tandai yang bagus, lalu salin ke folder lain.",
    steps: ["Buka folder foto", "Tandai tiap foto: pilih atau tolak", "Salin yang bagus"],
    safe: "NanoPott tidak pernah menghapus foto asli Anda.",
    open: "Buka folder foto",
    opening: "Membaca foto…",
    recent: "Lanjutkan pekerjaan sebelumnya",
    openArchive: "Buka arsip (.npot)",
  },
  startNew: {
    title: "Mulai baru",
    other: "Buka folder lain",
    otherText: (folder) =>
      `Kembali ke halaman awal. Tanda Anda di ${folder} tetap tersimpan, jadi bisa dilanjutkan nanti.`,
    again: "Ulangi folder ini dari nol",
    againText: (folder) =>
      `Menghapus semua tanda dan hasil pencarian di ${folder}, seperti baru pertama kali dibuka.`,
    note: "Di kedua pilihan, Anda memilih folder salinan yang baru. Foto asli dan salinan yang sudah dibuat tidak diubah.",
    confirmTitle: (folder) => `Ulangi ${folder} dari nol?`,
    warning: (marked) =>
      marked > 0
        ? `Tanda pada ${fotoId(marked)} dan hasil pencarian akan dihapus. Ini tidak bisa dibatalkan.`
        : "Hasil pencarian folder ini akan dihapus. Belum ada foto yang ditandai.",
    safe: "Foto asli dan salinan yang sudah dibuat tidak diubah.",
    back: "Kembali",
    confirm: "Ya, ulangi dari nol",
  },
  help: {
    title: "Cara kerja NanoPott",
    steps: [
      ["Pilih foto", "Lihat foto satu per satu dengan tombol panah. Tekan K untuk memilih atau X untuk menolak. Tekan M untuk menyalin foto ke folder salinan."],
      ["Foto mirip", "Foto yang diambil beruntun dikelompokkan, dan yang paling tajam diberi tanda mahkota."],
      ["Foto kembar", "Mencari file yang isinya sama persis, walaupun namanya berbeda."],
      ["Arsip", "Membungkus semua foto menjadi satu file yang lebih kecil. Hanya diperlukan kalau Anda ingin menghemat tempat."],
    ],
    safe: "Menolak foto hanya memberi tanda. NanoPott tidak pernah menghapus foto asli Anda.",
    shortcuts: "Tombol keyboard",
    keys: [
      ["← →", "Foto sebelumnya / berikutnya"],
      ["K", "Pilih"],
      ["X", "Tolak"],
      ["U", "Hapus tanda"],
      ["M", "Salin ke folder salinan"],
      ["Ctrl+Z", "Batalkan salinan terakhir"],
      ["Spasi", "Ukuran asli, untuk memeriksa fokus"],
      ["G", "Tampilkan banyak foto sekaligus"],
      ["F5", "Refresh folder"],
      ["1 – 4", "Pindah halaman"],
    ],
  },
  viewer: {
    of: (i, total) => `${num(i)} dari ${num(total)}`,
    empty: "Tidak ada foto di sini. Pilih saringan lain di bawah.",
    broken: "Foto ini tidak bisa ditampilkan. Filenya mungkin rusak atau sudah dipindahkan.",
    brokenHeif:
      "Foto ini tidak bisa ditampilkan. Foto HEIC memerlukan ekstensi HEIF dan HEVC dari Microsoft Store.",
    previous: "Foto sebelumnya",
    next: "Foto berikutnya",
    copy: "Salin ke folder",
    copyAgain: "Salin lagi",
    actualSize: "Perbesar",
    fit: "Tampilkan utuh",
    space: "Spasi",
  },
  footer: {
    show: "Tampilkan:",
    all: "Semua",
    unreviewed: "Belum ditandai",
    kept: "Dipilih",
    rejected: "Ditolak",
    copied: "Disalin",
    bursts: "Mirip",
    duplicates: "Kembar",
    undo: "Batalkan salinan",
    undoHint: "Batalkan salinan terakhir (Ctrl+Z)",
    grid: "Banyak foto",
    single: "Satu foto",
  },
  bursts: {
    title: "Foto mirip",
    text: "Foto yang diambil beruntun. Yang paling tajam di tiap kelompok sudah ditandai.",
    find: "Cari foto mirip",
    findAgain: "Cari ulang",
    emptyTitle: "Temukan yang terbaik dari tiap rangkaian",
    emptyText:
      "NanoPott mengelompokkan foto yang diambil berdekatan dan terlihat mirip, lalu menunjukkan mana yang paling tajam.",
    noneTitle: "Tidak ada foto mirip",
    noneText: "Jarak waktu antarfoto bisa diperpanjang di Pengaturan.",
    summary: (n) => `${num(n)} kelompok`,
    keepAll: "Pilih hanya yang paling tajam di semua kelompok",
    keepAllConfirm: (n) => `Ya, ubah tanda ${fotoId(n)}`,
    group: (n) => `Kelompok ${n}`,
    compare: "Bandingkan 2 paling tajam",
    keepBest: "Pilih yang paling tajam, tolak sisanya",
    copyBest: "Salin yang paling tajam, tolak sisanya",
    copyBestHint: "Pilih dan salin foto paling tajam, lalu tolak sisanya di kelompok ini",
    sharpness: "Ketajaman",
    overexposed: "Terlalu terang",
    overexposedHint: (pct) => `${pct}% bagian foto putih polos`,
    compareTitle: (n) => `Bandingkan: kelompok ${n}`,
  },
  search: {
    running: { duplicates: "Mencari foto kembar", similar: "Mencari foto mirip" },
    done: "Pencarian selesai",
    stopped: "Pencarian dihentikan",
    failed: "Pencarian tidak berhasil",
    intro: (n) => `Memeriksa ${fotoId(n)}. Foto Anda hanya dibaca, tidak diubah.`,
    step: {
      duplicates: "Cari file yang sama persis",
      similar: "Bandingkan foto yang mirip dan ketajamannya",
    },
    stepText: {
      duplicates: "File yang ukurannya sama dibandingkan seluruh isinya.",
      similar: "Foto yang diambil beruntun dibandingkan satu per satu.",
    },
    timeLeft: (seconds) =>
      seconds < 60
        ? `Sekitar ${num(seconds)} detik lagi`
        : `Sekitar ${num(Math.ceil(seconds / 60))} menit lagi`,
    foundSimilar: (groups, n) =>
      groups
        ? `Ditemukan ${num(groups)} kelompok foto mirip, seluruhnya ${fotoId(n)}.`
        : "Tidak ada foto mirip.",
    foundDuplicates: (n, size) =>
      n
        ? `Ditemukan ${num(n)} salinan berlebih yang memakai ${size}.`
        : "Tidak ada foto kembar. Semua foto berbeda.",
    copiesLeftOut: (n) =>
      `${num(n)} salinan dari file yang sama tidak ikut dibandingkan. Anda bisa melihatnya di Foto kembar.`,
    nextStep: {
      duplicates:
        "Belum ada yang dihapus atau ditandai. Anda yang menentukan nasib salinan berlebih itu.",
      similar:
        "Foto paling tajam di tiap kelompok sudah ditandai. Anda yang menentukan mana yang dipilih.",
    },
    showResults: "Lihat hasil",
    stoppedText: "Tidak ada foto yang diubah. Anda bisa mencari lagi kapan saja.",
  },
  duplicates: {
    title: "Foto kembar",
    text: "File yang isinya sama persis, walaupun namanya berbeda.",
    find: "Cari foto kembar",
    findAgain: "Cari ulang",
    emptyTitle: "Temukan foto yang tersimpan dua kali",
    emptyText: "Hanya file yang isinya sama persis yang muncul. Foto yang sekadar mirip tidak ikut.",
    noneTitle: "Tidak ada foto kembar",
    noneText: "Semua foto di folder ini berbeda.",
    summary: (n, size) => `${num(n)} salinan berlebih, ${size}`,
    rejectAll: "Tolak salinan berlebih",
    same: (n) => `${num(n)} file sama persis`,
    each: (size) => `masing-masing ${size}`,
    first: "File pertama",
    extra: "Salinan berlebih",
  },
  archive: {
    modes: {
      create: ["Buat arsip", "Simpan foto dalam satu file yang lebih kecil"],
      open: ["Buka arsip", "Lihat isinya atau ambil fotonya kembali"],
      small: ["Buat salinan kecil", "JPG ringan untuk dibagikan"],
    },
    needPhotosTitle: "Buka folder foto dulu",
    needPhotosText: "NanoPott perlu tahu foto mana yang mau dipakai.",
    create: {
      title: "Simpan foto dalam satu file yang lebih kecil",
      text: "Cocok untuk cadangan dan penyimpanan. Foto asli Anda tidak diubah atau dihapus.",
      now: "Sekarang",
      after: "Arsip, sekitar",
      saves: (size, pct) => `Hemat sekitar ${size} (${pct}%)`,
      inside: "Yang masuk ke arsip",
      full: "Kualitas penuh",
      small: "Hanya salinan kecil",
      left: "Tidak disimpan",
      duplicates: "Foto kembar (disimpan sekali)",
      question: "Foto mana yang mau disimpan?",
      all: "Semua foto",
      allText: "Semuanya dengan kualitas penuh. Pilih ini untuk cadangan.",
      smallRest: "Yang dipilih utuh, sisanya salinan kecil",
      smallRestText: "Sisanya bisa dilihat, tetapi tidak bisa kembali ke ukuran penuh.",
      keptOnly: "Hanya foto yang dipilih",
      keptOnlyText: "Foto lainnya tidak masuk ke arsip.",
      warnLeftOut: (n) =>
        `${fotoId(n)} TIDAK akan ada di arsip ini. Kalau foto aslinya dihapus, foto itu hilang.`,
      warnSmall: (n) =>
        `${fotoId(n)} hanya disimpan sebagai salinan kecil. Jangan hapus aslinya kalau Anda masih perlu ukuran penuh.`,
      nothing: "Belum ada foto yang dipilih, jadi arsipnya akan kosong.",
      doneLeftOut: (n) => `${fotoId(n)} tidak ada di arsip ini. Jangan hapus foto aslinya.`,
      doneSmall: (n) =>
        `${fotoId(n)} hanya disimpan sebagai salinan kecil. Jangan hapus aslinya kalau Anda masih perlu ukuran penuh.`,
      recommended: "Disarankan",
      button: "Buat arsip…",
      doneTitle: "Arsip sudah jadi",
      doneText: (from, to, pct) => `${from} menjadi ${to}, ${pct}% lebih kecil.`,
      check: "Periksa arsip",
      look: "Lihat isinya",
      another: "Buat arsip lagi",
      keepOriginals: "Jangan hapus foto asli sebelum arsipnya Anda periksa.",
    },
    open: {
      title: "Buka arsip",
      text: "Pilih file .npot untuk melihat isinya, memeriksanya, atau mengambil fotonya kembali.",
      button: "Pilih file arsip…",
      other: "Pilih file lain…",
      contains: (n, size) => `${fotoId(n)}, ${size}`,
      split: (full, small) => `${num(full)} kualitas penuh, ${num(small)} hanya salinan kecil`,
      allFull: "Semuanya kualitas penuh",
      getBack: "Ambil fotonya kembali",
      getBackText: "Pilih folder, lalu foto disimpan di sana sebagai file biasa.",
      which: "Foto yang mana?",
      everything: (n) => `Semua ${fotoId(n)}`,
      onlyFull: (n) => `Hanya kualitas penuh (${num(n)})`,
      restore: "Simpan foto ke folder…",
      menuTitle: "Ekstrak lewat klik kanan",
      menuText:
        "Klik kanan file .npot di Windows lalu pilih Ekstrak. Fotonya masuk ke folder baru di sebelah file itu.",
      menuTextWin11: "Di Windows 11, pilihannya ada di Tampilkan opsi lainnya.",
      menuLabel: "Ekstrak ke folder",
      menuOn: "Aktifkan",
      menuOff: "Matikan",
      checkTitle: "Periksa kerusakan",
      checkText: "Membaca seluruh arsip dan memastikan setiap foto bisa dibuka.",
      check: "Periksa sekarang",
      ok: (n) => `Arsip dalam keadaan baik. Semua ${fotoId(n)} bisa dibaca.`,
      damaged: (bad) => `${fotoId(bad)} di arsip ini rusak.`,
      restored: (n) => `${fotoId(n)} disimpan ke:`,
      restoredSmall: (n) => `${num(n)} di antaranya hanya salinan kecil.`,
      list: "Foto di arsip ini",
      search: "Cari nama file…",
      nothing: "Tidak ada foto dengan nama itu.",
      more: (n) => `Menampilkan ${num(n)} foto pertama. Cari namanya untuk menemukan yang lain.`,
      view: "Lihat",
      saveOne: "Simpan…",
      full: "Kualitas penuh",
      small: "Salinan kecil",
      duplicate: "Kembar",
    },
    small: {
      title: "Buat salinan kecil",
      text: (px) =>
        `Membuat JPG ringan (sisi terpanjang ${px} piksel) yang cepat dikirim lewat chat atau email. Foto asli Anda tidak diubah.`,
      which: "Foto yang mana?",
      choices: {
        all: {
          label: "Semua foto",
          text: "semua isi folder ini, tanpa terkecuali",
          none: "Tidak ada foto di folder ini.",
        },
        kept: {
          label: "Foto yang dipilih",
          text: "yang Anda tandai dengan Pilih",
          none: "Belum ada foto yang ditandai dengan Pilih.",
        },
        best_similar: {
          label: "Foto yang unggul dari Foto mirip",
          text: "yang paling tajam di tiap kelompok",
          none: "Belum ada kelompok. Cari dulu di tab Foto mirip.",
        },
        best_duplicates: {
          label: "Foto yang unggul dari Foto kembar",
          text: "satu dari tiap kelompok file yang sama",
          none: "Belum ada kelompok. Cari dulu di tab Foto kembar.",
        },
      },
      folder: "Simpan ke",
      noFolder: "Folder belum dipilih",
      pick: "Pilih folder…",
      change: "Ganti folder…",
      sameFolder:
        "Ini folder foto asli Anda. Salinannya akan tercampur dengan foto asli dan ikut muncul sebagai foto tambahan setelah Refresh. Sebaiknya pilih folder lain.",
      start: "Mulai",
      startHint: "Pilih folder dulu.",
      dialogTitle: {
        running: "Membuat salinan kecil",
        done: "Salinan kecil sudah jadi",
        stopped: "Dihentikan",
        failed: "Salinan kecil gagal dibuat",
      },
      working: "Sedang membuat salinan kecil…",
      done: (n) => `${fotoId(n)} selesai dibuat. Foto asli Anda tidak diubah.`,
      failed: (n) => `${fotoId(n)} tidak bisa dibaca atau disimpan.`,
      stopped: "Salinan yang sudah sempat dibuat tetap ada di folder.",
      rowPhotos: "Foto",
      rowPixels: "Ukuran gambar",
      rowSize: "Ukuran file",
      rowNames: "Nama file",
      rowFolder: "Disimpan di",
      pixels: (px) => `Sisi terpanjang maksimal ${px} piksel`,
      sizeChange: (from, to) => `${from} menjadi ${to}`,
      names: "Sama dengan aslinya, berakhiran .proxy.jpg",
      showFolder: "Buka folder",
    },
  },
  settings: {
    title: "Pengaturan",
    copyFolder: "Folder salinan",
    copyFolderText: "Foto yang disalin dengan M masuk ke sini.",
    notChosen: "Belum dipilih",
    subfolders: "Buka juga foto di dalam subfolder",
    subfoldersText: "Berlaku saat folder dibuka atau di-refresh berikutnya.",
    method: "Bagaimana foto disalin?",
    methods: {
      auto_reflink_hardlink_copy: [
        "Otomatis",
        "Paling cepat dan hemat tempat. Di drive yang sama, salinan bisa terhubung dengan aslinya: kalau satu diedit, yang lain ikut berubah.",
      ],
      reflink_then_copy: [
        "Salinan terpisah",
        "Salinan tidak pernah terhubung dengan aslinya. Pilih ini kalau Anda mengedit foto di folder salinan.",
      ],
      always_copy: ["Selalu salin penuh", "Cara paling sederhana. Lebih lambat dan paling banyak memakan tempat."],
    },
    linked: "Dengan folder Anda sekarang, salinan terhubung dengan aslinya. Mengedit yang satu juga mengubah yang lain.",
    notLinked: "Dengan folder Anda sekarang, salinan adalah file terpisah. Aman untuk diedit.",
    advanced: "Pengaturan lainnya",
    collision: "Kalau nama file sudah ada di folder salinan",
    collisions: {
      skip_if_identical_else_rename: "Lewati foto yang sama, ganti nama foto yang berbeda",
      always_rename: "Selalu simpan keduanya dengan nama baru",
      overwrite: "Timpa file yang sudah ada",
    },
    gap: (s) => `Foto mirip: jarak paling lama ${s} detik`,
    smallSize: (px) => `Salinan kecil: sisi terpanjang ${px} piksel`,
    smallQuality: (q) => `Salinan kecil: kualitas ${q} dari 100`,
    prepare: "Siapkan semua gambar kecil sekarang",
    prepareText: "Membuat gulir lebih lancar di folder yang sangat besar.",
  },
  extract: {
    working: "Mengekstrak foto…",
    failed: "Arsip ini tidak bisa diekstrak.",
    done: (n) => `${fotoId(n)} sudah diekstrak.`,
    small: (n) =>
      `${num(n)} di antaranya hanya salinan kecil, ada di folder "_proxies". Arsip ini tidak punya versi ukuran penuhnya.`,
  },
  progress: {
    proxy: "Membuat salinan kecil",
    warm_cache: "Menyiapkan gambar kecil",
    pack: "Membuat arsip",
    verify: "Memeriksa arsip",
    restore: "Menyimpan foto",
  },
  tasks: {
    open: "Membuka folder",
    close: "Menutup folder",
    startOver: "Mengulang folder",
    refresh: "Refresh",
    marks: "Mengubah tanda",
    copy: "Menyalin",
    undo: "Membatalkan salinan",
    thumbs: "Menyiapkan gambar kecil",
    pack: "Membuat arsip",
    openArchive: "Membuka arsip",
    check: "Memeriksa arsip",
    restore: "Menyimpan foto",
    settings: "Menyimpan pengaturan",
    folder: "Memilih folder",
  },
  toast: {
    stopped: (task) => `${task}: dihentikan`,
    failed: (task, why) => `${task} tidak berhasil: ${why}`,
    stopping: "Menghentikan…",
    noPhotos: (dir) => `Tidak ada foto JPG atau HEIC di ${dir}`,
    opened: (n, size) => `${fotoId(n)} dibuka (${size})`,
    restoredMarks: "Tanda Anda sebelumnya sudah kembali.",
    startedOver: (n) => `${fotoId(n)} dimulai lagi dari nol`,
    refreshed: (added, removed) =>
      added || removed
        ? `Folder dibaca ulang: ${num(added)} foto baru, ${num(removed)} sudah tidak ada`
        : "Folder dibaca ulang: tidak ada perubahan",
    copyFolderSaved: (dir) => `Salinan akan masuk ke ${dir}`,
    copied: (name) => `${name} disalin`,
    linked: (name) => `${name} disalin (terhubung dengan aslinya)`,
    already: (name) => `${name} sudah ada di folder salinan`,
    undone: (name) => `Salinan ${name} dihapus`,
    undoKept: (name) =>
      `${name} tidak dihapus: file itu sudah ada sebelumnya, sudah diedit, atau tinggal satu-satunya`,
    marked: (n) => `Tanda ${fotoId(n)} diubah`,
    groupDone: "Foto paling tajam dipilih, sisanya ditolak",
    groupCopied: "Foto paling tajam disalin, sisanya ditolak",
    thumbs: (n) => `Gambar kecil untuk ${fotoId(n)} sudah siap`,
    archiveReady: "Arsip sudah jadi",
    savedOne: (name) => `${name} disimpan`,
    savedOneSmall: (name) => `${name} disimpan (salinan kecil)`,
    settingsSaved: "Pengaturan disimpan",
  },
  dialogs: {
    photos: "Pilih folder berisi foto Anda",
    copy: "Pilih folder untuk salinan",
    small: "Pilih folder untuk salinan kecil",
    restore: "Pilih folder untuk menyimpan foto",
    openArchive: "Pilih arsip (.npot)",
    saveArchive: "Simpan arsip sebagai",
  },
  noDate: "Tanpa tanggal",
};

const TEXTS: Record<Language, Text> = { en, id };
const STORAGE_KEY = "nanopott.language";

function initialLanguage(): Language {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "en" || saved === "id") return saved;
  return navigator.language.toLowerCase().startsWith("id") ? "id" : "en";
}

let current: Language = initialLanguage();
document.documentElement.lang = current;
const listeners = new Set<() => void>();

export function setLanguage(next: Language): void {
  current = next;
  localStorage.setItem(STORAGE_KEY, next);
  document.documentElement.lang = next;
  listeners.forEach((notify) => notify());
}

/** Number and date format of the chosen language. */
export function locale(): string {
  return current === "id" ? "id-ID" : "en-GB";
}

export function useLanguage(): Language {
  return useSyncExternalStore(
    (notify) => {
      listeners.add(notify);
      return () => listeners.delete(notify);
    },
    () => current,
  );
}

export function useText(): Text {
  return TEXTS[useLanguage()];
}

/** For code outside components; read it again for every message. */
export function text(): Text {
  return TEXTS[current];
}
