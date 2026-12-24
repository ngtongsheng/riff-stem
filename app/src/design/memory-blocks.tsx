// The card's memory as blocks, with what each look stands for under them. It takes the height that is left over.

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
    <div className="ui-memory">
      <div className="ui-memory-grid" role="img" aria-label={label}>
        {blocks.map(({ fromGb, state }) => (
          <span key={fromGb} className={`ui-memory-block ui-memory-${state}`} />
        ))}
      </div>
      <div className="ui-memory-legend">
        <span>
          <span className="ui-memory-key ui-memory-used" />
          In use {inUse} GB
        </span>
        <span>
          <span className="ui-memory-key ui-memory-stem" />
          For Stem
        </span>
        <span>
          <span className="ui-memory-key ui-memory-off" />
          Off limits
        </span>
      </div>
    </div>
  );
}
