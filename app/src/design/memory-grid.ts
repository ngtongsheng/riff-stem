// How graphics memory is drawn: which blocks are in use, which Stem may take and which are off limits. All amounts are
// in GB and need not be whole.

export type BlockState = "used" | "stem" | "off";

const MOST_BLOCKS = 32;

export function memoryGrid(totalGb: number, inUseGb: number, limitGb: number | null) {
  const total = Math.round(totalGb);
  const inUse = Math.min(Math.round(inUseGb), total);
  const limit = limitGb === null ? total : Math.min(Math.round(limitGb), total);
  let perBlock = 1;
  while (total / perBlock > MOST_BLOCKS) perBlock *= 2;
  const count = Math.ceil(total / perBlock);
  // A block that is touched at all is in use; one for Stem lies wholly under the limit.
  const used = Math.ceil(inUse / perBlock);
  const allowed = limit === total ? count : Math.floor(limit / perBlock);
  const blocks = Array.from({ length: count }, (_, at) => {
    const state: BlockState = at < used ? "used" : at < allowed ? "stem" : "off";
    return { fromGb: at * perBlock, state };
  });
  const limitText = limit === total ? "no limit" : `limit ${limit} GB`;
  return { blocks, inUse, label: `${total} GB graphics memory, ${inUse} GB in use, ${limitText}` };
}
