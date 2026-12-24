// The order and sizes of three tiles that show parts of a whole.

export interface SizeTile {
  name: string;
  /** The size as it reads, such as "1.6 GB". */
  text: string;
  /** In any unit, the same for all three. */
  size: number;
}

export type SizeTileSet = readonly [SizeTile, SizeTile, SizeTile];

/** Largest first, each with its share of the whole in percent. Three empty ones share alike. */
export function rankTiles(tiles: SizeTileSet) {
  const total = tiles.reduce((sum, { size }) => sum + size, 0);
  const share = ({ size }: SizeTile) => (total > 0 ? (size / total) * 100 : 100 / tiles.length);
  const [first, second, third] = [...tiles].sort((a, b) => b.size - a.size);
  return [
    { ...first, share: share(first) },
    { ...second, share: share(second) },
    { ...third, share: share(third) },
  ] as const;
}
