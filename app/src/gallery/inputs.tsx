// What the "Add songs" window holds, where files go, and the one-line warning.

import { Card } from "../design/card.tsx";
import { DropZone } from "../design/drop-zone.tsx";
import { FileCard } from "../design/file-card.tsx";
import { Notice } from "../design/notice.tsx";
import { PathField } from "../design/path-field.tsx";
import { TextField } from "../design/text-field.tsx";
import { State, States } from "./state.tsx";

const press = () => {};
export const DROP = {
  title: "Drop songs or folder, or click to browse",
  hint: "MP3 · M4A · FLAC · WAV · OGG · Opus",
};

export function DropZoneStates() {
  return (
    <States ground="surface">
      <State name="resting: hover it" width={480}>
        <DropZone {...DROP} onBrowse={press} />
      </State>
      <State name="roomy: nothing chosen yet" width={480}>
        <DropZone {...DROP} roomy onBrowse={press} />
      </State>
      <State name="files held over" width={480}>
        <DropZone {...DROP} over onBrowse={press} />
      </State>
    </States>
  );
}

export function TextFieldStates() {
  return (
    <States ground="surface">
      <State name="empty" width={480}>
        <TextField label="Song link" type="url" placeholder="Paste a link" />
      </State>
      <State name="filled" width={480}>
        <TextField label="Song link, filled" type="url" defaultValue="https://example.com/watch?v=glass-harbor" />
      </State>
      <State name="error" width={480}>
        <TextField label="Song link, refused" defaultValue="glass harbor" error="Not a web link" />
      </State>
    </States>
  );
}

export function FileCardStates() {
  return (
    <States ground="surface">
      <State name="file" width={480}>
        <FileCard name="Glass Harbor" onRemove={press} />
      </State>
      <State name="long name" width={240}>
        <FileCard name="North Window, the long evening version" onRemove={press} />
      </State>
    </States>
  );
}

export function PathFieldStates() {
  return (
    <States ground="surface">
      <State name="save to" width={732}>
        <PathField text="Save to Music\Stems" onBrowse={press} />
      </State>
      <State name="one song" width={344}>
        <PathField text="Music\Stems\Midnight Drive" onBrowse={press} />
      </State>
      <State name="long path" width={344}>
        <PathField text="D:\Projects\Rehearsal recordings\Stems\Midnight Drive" onBrowse={press} />
      </State>
      <State name="white, to change a long folder" width={454}>
        <Card tone="coral">
          <PathField
            tone="white"
            action="Change"
            text={"D:\\Rehearsal recordings\\Band archive\\Long evening sessions\\Stem models\\sstem"}
            onBrowse={press}
          />
        </Card>
      </State>
    </States>
  );
}

export function NoticeStates() {
  return (
    <States ground="surface">
      <State name="warning" width={480}>
        <Notice tone="warning">No GPU: splitting on the CPU is slower</Notice>
      </State>
      <State name="error" width={480}>
        <Notice tone="error">The link could not be downloaded</Notice>
      </State>
      <State name="done" width={480}>
        <Notice tone="done">Midnight Drive was saved to Music\Stems\Midnight Drive</Notice>
      </State>
      <State name="too long for one line" width={240}>
        <Notice tone="error">The file is not audio that can be read</Notice>
      </State>
    </States>
  );
}
