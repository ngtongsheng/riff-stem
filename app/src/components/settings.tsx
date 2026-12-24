// The Settings screen: the graphics card on the left, what Stem keeps on disk on the right.

import type { SplitSettings } from "../api.ts";
import { Heading } from "../design/heading.tsx";
import { IconButton } from "../design/icon-button.tsx";
import { Notice } from "../design/notice.tsx";
import { DiskCard } from "./settings-disk.tsx";
import { GpuCard } from "./settings-gpu.tsx";
import { keptText } from "./settings-text.ts";
import type { Run } from "./use-backend.ts";
import { type DiskCache, useDiskCache } from "./use-disk-cache.ts";
import "./settings.css";

interface SettingsProps {
  split: SplitSettings;
  running: boolean;
  /** The last thing the backend refused. */
  error?: string;
  onChange: (split: SplitSettings) => void;
  run: Run;
  reloadModels: () => Promise<void>;
  onBack: () => void;
}

/** One line at a time, the most urgent first. */
function notice(error: string | undefined, { kept, info }: DiskCache) {
  if (error) return <Notice tone="error">{error}</Notice>;
  if (kept.length > 0) return <Notice tone="warning">{keptText(kept)}</Notice>;
  if (info?.nextFolder) return <Notice tone="warning">{`From the next start, Stem uses ${info.nextFolder}`}</Notice>;
  return null;
}

export function Settings({ split, running, error, onChange, run, reloadModels, onBack }: SettingsProps) {
  const cache = useDiskCache(run, reloadModels);
  return (
    <main className="app-screen settings">
      <div className="app-screen-head" data-tauri-drag-region>
        <IconButton tone="quiet" icon="arrow-left" label="Back" onClick={onBack} />
        <Heading level="page">Settings</Heading>
        <div className="settings-notice" data-tauri-drag-region>
          {notice(error, cache)}
        </div>
      </div>
      <div className="settings-cards" data-tauri-drag-region>
        <GpuCard split={split} onChange={onChange} run={run} />
        <DiskCard cache={cache} running={running} />
      </div>
    </main>
  );
}
