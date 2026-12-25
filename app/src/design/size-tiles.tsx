// Three parts of a whole as tiles sized by their share: the largest on top, the other two side by side below. A tile
// never gets smaller than its text; three empty ones are alike. It takes the height that is left over.

import { Stack } from "@ngtongsheng/design-system";
import { rankTiles, type SizeTileSet } from "./tile-ranks.ts";
import "./base.css";
import "./size-tiles.css";

interface SizeTilesProps {
  tiles: SizeTileSet;
}

interface TileProps {
  rank: 1 | 2 | 3;
  name: string;
  text: string;
  grow: number;
}

function Tile({ rank, name, text, grow }: TileProps) {
  return (
    <Stack gap={8} className={`ui-size-tile ui-size-tile-${rank}`} style={{ flexGrow: grow }}>
      <span className="ui-size-tile-text">{text}</span>
      <span>{name}</span>
    </Stack>
  );
}

export function SizeTiles({ tiles }: SizeTilesProps) {
  const [first, second, third] = rankTiles(tiles);
  const rest = second.share + third.share;
  // Each of the two by its share of their row; two empty ones halve it.
  const inRow = (share: number) => (rest > 0 ? (share / rest) * 100 : 50);
  // With nothing to share out, the three stand one under the other, all alike.
  if (first.size === 0) {
    return (
      <Stack gap={8} className="ui-size-tiles">
        <Tile rank={1} name={first.name} text={first.text} grow={1} />
        <Tile rank={2} name={second.name} text={second.text} grow={1} />
        <Tile rank={3} name={third.name} text={third.text} grow={1} />
      </Stack>
    );
  }
  return (
    <Stack gap={8} className="ui-size-tiles">
      <Tile rank={1} name={first.name} text={first.text} grow={first.share} />
      <Stack direction="row" gap={8} className="ui-size-tiles-row" style={{ flexGrow: rest }}>
        <Tile rank={2} name={second.name} text={second.text} grow={inRow(second.share)} />
        <Tile rank={3} name={third.name} text={third.text} grow={inRow(third.share)} />
      </Stack>
    </Stack>
  );
}
