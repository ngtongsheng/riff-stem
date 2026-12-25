// The disk card: what the cache takes, where it is, and the buttons that change, open and clear it.

import { Button } from "../design/button.tsx";
import { Card } from "../design/card.tsx";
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
  if (!info) return <Card tone="coral" className="settings-disk" />;
  const total = sizeText(info.modelsBytes + info.runtimeBytes + info.toolsBytes);
  return (
    <Card tone="coral" className="settings-disk">
      <Figure text={total} hint="on disk" />
      <SizeTiles
        tiles={[
          tile(PART_NAMES.models, info.modelsBytes),
          tile(PART_NAMES.runtime, info.runtimeBytes),
          tile(PART_NAMES.tools, info.toolsBytes),
        ]}
      />
      <Heading level="section">Models folder</Heading>
      <PathField tone="white" action="Change" text={folderText(info.folder)} onBrowse={cache.change} />
      <div className="settings-pair">
        <Button tone="white" onClick={cache.openFolder}>
          Open folder
        </Button>
        <Button tone="danger" disabled={running} onClick={cache.askToClear}>
          Clear cache
        </Button>
      </div>
      {cache.asking && (
        <ClearCacheDialog size={total} clearing={cache.clearing} onCancel={cache.cancelClear} onClear={cache.clear} />
      )}
    </Card>
  );
}
