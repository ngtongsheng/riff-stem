// Things that hold or show: cards, headings and a song's status.

import { Badge } from "../design/badge.tsx";
import { Card } from "../design/card.tsx";
import { Heading } from "../design/heading.tsx";
import { ProgressBar } from "../design/progress-bar.tsx";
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
