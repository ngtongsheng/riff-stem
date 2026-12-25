// The disk card: what the cache takes, where it is, and the buttons that change, open and clear it.

import { Button, Card, Stack } from "@ngtongsheng/design-system";
import { Figure } from "../design/figure.tsx";
import { Heading } from "../design/heading.tsx";
import { PathField } from "../design/path-field.tsx";
import { SizeTiles } from "../design/size-tiles.tsx";
import type { SizeTile } from "../design/tile-ranks.ts";
import { ClearCacheDialog } from "./clear-cache-dialog.tsx";
import { folderText, PART_NAMES, sizeText } from "./settings-text.ts";
import type { DiskCache } from "./use-disk-cache.ts";

const tile = (name: string, bytes: number): SizeTile => ({ name, text: sizeText(bytes), size: bytes });

interface DiskCardProps {
  cache: DiskCache;
  /** A run is on, so nothing can be cleared. */
  running: boolean;
}

export function DiskCard({ cache, running }: DiskCardProps) {
  const { info } = cache;
  const total = info ? sizeText(info.modelsBytes + info.runtimeBytes + info.toolsBytes) : "";
  return (
    <div className="app-cell settings-disk">
      <Card hue="coral">
        {info && (
          <Stack gap={16} className="app-fill settings-content">
            <Stack gap={8} className="app-fill">
              <Figure text={total} hint="on disk" />
              <SizeTiles
                tiles={[
                  tile(PART_NAMES.models, info.modelsBytes),
                  tile(PART_NAMES.runtime, info.runtimeBytes),
                  tile(PART_NAMES.tools, info.toolsBytes),
                ]}
              />
            </Stack>
            <Stack gap={8}>
              <Heading level="section">Models folder</Heading>
              <PathField tone="white" action="Change" text={folderText(info.folder)} onBrowse={cache.change} />
              <Stack direction="row" gap={8}>
                <Button label="Open folder" tone="white" wide onClick={cache.openFolder} />
                <Button label="Clear cache" tone="white" wide disabled={running} onClick={cache.askToClear} />
              </Stack>
            </Stack>
          </Stack>
        )}
      </Card>
      {total && cache.asking && (
        <ClearCacheDialog size={total} clearing={cache.clearing} onCancel={cache.cancelClear} onClear={cache.clear} />
      )}
    </div>
  );
}
