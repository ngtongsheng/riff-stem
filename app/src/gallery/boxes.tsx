// Things that hold or show: cards, headings and a song's status.

import { Fragment } from "react";
import { Badge } from "../design/badge.tsx";
import { Caption } from "../design/caption.tsx";
import { Card } from "../design/card.tsx";
import { Columns } from "../design/columns.tsx";
import { EmptyArea } from "../design/empty-area.tsx";
import { Figure } from "../design/figure.tsx";
import { Heading } from "../design/heading.tsx";
import { IconButton } from "../design/icon-button.tsx";
import { Paragraph } from "../design/paragraph.tsx";
import { PlayButton } from "../design/play-button.tsx";
import { ProgressBar } from "../design/progress-bar.tsx";
import { ScrollArea } from "../design/scroll-area.tsx";
import { SongRow } from "../design/song-row.tsx";
import { State, States } from "./state.tsx";

export function CardStates() {
  return (
    <States>
      <State name="surface, with a group on it" width={376}>
        <Card tone="surface">
          <Heading level="section">Options</Heading>
          <Card tone="group">
            <span>A row on the group</span>
          </Card>
        </Card>
      </State>
      <State name="bar" width={376}>
        <Card tone="bar">
          <Caption tone="strong">A row of controls</Caption>
        </Card>
      </State>
      <State name="blue" width={376}>
        <Card tone="blue">
          <Heading level="section">Run on</Heading>
        </Card>
      </State>
      <State name="coral" width={376}>
        <Card tone="coral">
          <Heading level="section">Models folder</Heading>
        </Card>
      </State>
    </States>
  );
}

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
  const remove = <IconButton icon="close" label="Remove Midnight Drive" size="small" onClick={press} />;
  const play = <PlayButton playing={false} label="Play Midnight Drive" disabled onClick={press} />;
  return (
    <States ground="surface">
      <State name="with its progress" width={732}>
        <SongRow
          name="Midnight Drive"
          play={play}
          badge={<Badge tone="splitting">Splitting</Badge>}
          progress={<ProgressBar label="Midnight Drive" tone="splitting" value={0.62} />}
          remove={remove}
        />
      </State>
      <State name="failed, long name and reason" width={648}>
        <SongRow
          name="A very long song name that does not fit its column"
          play={play}
          badge={<Badge tone="failed">Failed</Badge>}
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
        <EmptyArea title={'No songs yet. Choose "Add songs" to start.'} />
      </State>
    </States>
  );
}

export function ParagraphStates() {
  return (
    <States ground="surface">
      <State name="one line" width={376}>
        <Paragraph>Your stems and settings stay.</Paragraph>
      </State>
      <State name="more than one line" width={376}>
        <Paragraph>In the default folder this also clears them for the sstem command, which shares it.</Paragraph>
      </State>
    </States>
  );
}

export function ScrollAreaStates() {
  return (
    <States>
      <State name="more than fits" width={376}>
        <div className="gallery-scroll">
          <Card tone="surface">
            <ScrollArea gap="tight">
              {["One", "Two", "Three", "Four", "Five", "Six", "Seven"].map((row) => (
                <Card key={row} tone="group">
                  <span>{row}</span>
                </Card>
              ))}
            </ScrollArea>
          </Card>
        </div>
      </State>
    </States>
  );
}

export function ColumnsStates() {
  return (
    <States ground="surface">
      <State name="one column with more than fits" width={732}>
        <div className="gallery-scroll">
          <Columns>
            {[["One", "Two", "Three", "Four", "Five"], ["Six", "Seven"], ["Eight"]].map((column) => (
              <Fragment key={column[0]}>
                {column.map((row) => (
                  <Card key={row} tone="group">
                    <span>{row}</span>
                  </Card>
                ))}
              </Fragment>
            ))}
          </Columns>
        </div>
      </State>
    </States>
  );
}

export function HeadingStates() {
  return (
    <States ground="surface">
      <State name="page">
        <Heading level="page">Queue · 3</Heading>
      </State>
      <State name="page">
        <Heading level="page">Splitting 3 songs</Heading>
      </State>
      <State name="section">
        <Heading level="section">Model</Heading>
      </State>
    </States>
  );
}

export function FigureStates() {
  return (
    <States ground="surface">
      <State name="with its hint">
        <Figure text="3.1 GB" hint="on disk" />
      </State>
      <State name="too long for its room" width={376}>
        <Figure text="RTX 4080 SUPER Laptop GPU" hint="CUDA 13.5 · driver 621.40" />
      </State>
    </States>
  );
}

export function BadgeStates() {
  return (
    <States ground="surface">
      <State name="ready">
        <Badge tone="ready">Ready</Badge>
      </State>
      <State name="downloading">
        <Badge tone="downloading">Downloading</Badge>
      </State>
      <State name="splitting">
        <Badge tone="splitting">Splitting</Badge>
      </State>
      <State name="done">
        <Badge tone="done">Done</Badge>
      </State>
      <State name="failed">
        <Badge tone="failed">Failed</Badge>
      </State>
    </States>
  );
}

const BARS = [
  { name: "ready", tone: "ready", value: 0 },
  { name: "downloading, 30%", tone: "downloading", value: 0.3 },
  { name: "splitting, 62%", tone: "splitting", value: 0.62 },
  { name: "done", tone: "done", value: 1 },
  { name: "failed, 40%", tone: "failed", value: 0.4 },
  { name: "saving, 60%", tone: "saving", value: 0.6 },
  { name: "indeterminate, splitting", tone: "splitting", value: undefined },
  { name: "indeterminate, downloading", tone: "downloading", value: undefined },
] as const;

export function ProgressBarStates() {
  return (
    <States ground="surface">
      {BARS.map(({ name, tone, value }) => (
        <State key={name} name={name} width={314}>
          <ProgressBar label={name} tone={tone} value={value} />
        </State>
      ))}
    </States>
  );
}
