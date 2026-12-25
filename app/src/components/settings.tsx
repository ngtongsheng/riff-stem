// The Settings screen: the graphics card on the left, what Stem keeps on disk on the right.

import { Stack } from "@ngtongsheng/design-system";
import type { SplitSettings } from "../api.ts";
import { Heading } from "../design/heading.tsx";
import { NoticeLine } from "./notice-line.tsx";
import { ScreenHead } from "./screen-head.tsx";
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
  if (error) return <NoticeLine tone="failed" text={error} />;
  if (kept.length > 0) return <NoticeLine tone="waiting" text={keptText(kept)} />;
  if (info?.nextFolder) return <NoticeLine tone="waiting" text={`From the next start, Stem uses ${info.nextFolder}`} />;
  return null;
}

export function Settings({ split, running, error, onChange, run, reloadModels, onBack }: SettingsProps) {
  const cache = useDiskCache(run, reloadModels);
  return (
    <Stack gap={16} className="app-screen">
      <ScreenHead onBack={onBack}>
        <Heading level="page">Settings</Heading>
        <div className="settings-notice">{notice(error, cache)}</div>
      </ScreenHead>
      <Stack direction="row" gap={16} className="settings-cards">
        <GpuCard split={split} onChange={onChange} run={run} />
        <DiskCard cache={cache} running={running} />
      </Stack>
    </Stack>
  );
}
