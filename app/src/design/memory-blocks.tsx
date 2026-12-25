// The card's memory as blocks, with what each look stands for under them. It takes the height that is left over.

import { Grid, Stack } from "@ngtongsheng/design-system";
import { memoryGrid } from "./memory-grid.ts";
import "./base.css";
import "./memory-blocks.css";

interface MemoryBlocksProps {
  totalGb: number;
  inUseGb: number;
  /** Counts what is in use too; null for no limit. */
  limitGb: number | null;
}

export function MemoryBlocks({ totalGb, inUseGb, limitGb }: MemoryBlocksProps) {
  const { blocks, inUse, label } = memoryGrid(totalGb, inUseGb, limitGb);
  return (
    <Stack gap={8} className="ui-memory">
      <Grid columns={8} gap={8} className="ui-memory-grid" role="img" aria-label={label}>
        {blocks.map(({ fromGb, state }) => (
          <span key={fromGb} className={`ui-memory-block ui-memory-${state}`} />
        ))}
      </Grid>
      <Stack direction="row" gap={16} className="ui-memory-legend">
        <Stack as="span" direction="row" gap={8} align="center">
          <span className="ui-memory-key ui-memory-used" />
          In use {inUse} GB
        </Stack>
        <Stack as="span" direction="row" gap={8} align="center">
          <span className="ui-memory-key ui-memory-stem" />
          For Stem
        </Stack>
        <Stack as="span" direction="row" gap={8} align="center">
          <span className="ui-memory-key ui-memory-off" />
          Off limits
        </Stack>
      </Stack>
    </Stack>
  );
}
