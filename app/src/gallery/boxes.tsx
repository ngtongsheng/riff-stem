// Things that hold or show: rows and a song's status.

import { Badge, Block, Button, Card, ProgressBar } from "@ngtongsheng/design-system";
import { Caption } from "../design/caption.tsx";
import { DownloadBar } from "../design/download-bar.tsx";
import { EmptyArea } from "../design/empty-area.tsx";
import { ScrollArea } from "../design/scroll-area.tsx";
import { SongRow } from "../design/song-row.tsx";
import { State, States } from "./state.tsx";

export function CaptionStates() {
  return (
    <States ground="surface">
      <State name="strong">
        <Caption tone="strong">1:24</Caption>
      </State>
      <State name="soft">
        <Caption tone="soft">3:42</Caption>
      </State>
    </States>
  );
}

const press = () => {};

export function SongRowStates() {
  const remove = (
    <Button iconOnly size="small" tone="quiet" icon="close" label="Remove Midnight Drive" onClick={press} />
  );
  const play = (
    <Button iconOnly size="small" tone="quiet" icon="play" label="Play Midnight Drive" disabled onClick={press} />
  );
  return (
    <States ground="surface">
      <State name="with its progress" width={732}>
        <SongRow
          name="Midnight Drive"
          play={play}
          badge={
            <Badge fixed tone="working">
              Splitting
            </Badge>
          }
          progress={<ProgressBar label="Midnight Drive" value={0.62} />}
          remove={remove}
        />
      </State>
      <State name="failed, long name and reason" width={648}>
        <SongRow
          name="A very long song name that does not fit its column"
          play={play}
          badge={
            <Badge fixed tone="failed">
              Failed
            </Badge>
          }
          reason="cannot read Broken Tape.mp3: the file ends before the first audio frame could be decoded"
          remove={remove}
        />
      </State>
    </States>
  );
}

export function EmptyAreaStates() {
  return (
    <States ground="surface">
      <State name="nothing yet" width={376}>
        <EmptyArea title="No songs yet" />
      </State>
    </States>
  );
}

export function ScrollAreaStates() {
  return (
    <States>
      <State name="more than fits" width={376}>
        <div className="gallery-scroll">
          <Card>
            <ScrollArea>
              {["One", "Two", "Three", "Four", "Five", "Six", "Seven"].map((row) => (
                <Block key={row}>
                  <span>{row}</span>
                </Block>
              ))}
            </ScrollArea>
          </Card>
        </div>
      </State>
    </States>
  );
}

export function DownloadBarStates() {
  return (
    <States ground="surface">
      <State name="30%" width={314}>
        <DownloadBar label="Downloading, 30%" value={0.3} />
      </State>
      <State name="size unknown" width={314}>
        <DownloadBar label="Downloading, size unknown" />
      </State>
    </States>
  );
}
