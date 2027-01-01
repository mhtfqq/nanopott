import type {
  ArchiveManifest,
  ArchiveSavingsEstimate,
  PackOptions,
  PackReport,
  PhotoChoice,
  RestoreReport,
  VerifyReport,
} from "../../types";

export interface OpenArchive {
  path: string;
  manifest: ArchiveManifest;
}

export interface ArchivePanelProps {
  hasPhotos: boolean;
  estimate: ArchiveSavingsEstimate | null;
  packOptions: PackOptions;
  packReport: PackReport | null;
  /** How many small copies each choice makes. */
  smallCounts: Record<PhotoChoice, number>;
  smallDir: string | null;
  sourceDir: string | null;
  openArchive: OpenArchive | null;
  isBusy: boolean;
  onPickSource: () => void;
  onUpdatePackOptions: (next: PackOptions) => void;
  onPack: () => void;
  onPackAgain: () => void;
  onPickSmallDir: () => void;
  onExportSmall: (which: PhotoChoice, count: number) => void;
  onOpenArchive: () => void;
  onSaveEntry: (entryIndex: number) => void;
  onVerify: (path: string) => Promise<VerifyReport | null>;
  onRestore: (fullQualityOnly: boolean) => Promise<RestoreReport | null>;
}
