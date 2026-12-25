// The modal dialogs and the export popup, filled as on the boards. `&open=white`, `yellow`, `locked`, `popup` or
// `saving` opens one on load, for pictures.

import { Fragment, useState } from "react";
import { Button } from "../design/button.tsx";
import { Card } from "../design/card.tsx";
import { Columns } from "../design/columns.tsx";
import { Dialog } from "../design/dialog.tsx";
import { DropZone } from "../design/drop-zone.tsx";
import { FileCard } from "../design/file-card.tsx";
import { Heading } from "../design/heading.tsx";
import { ModelCard } from "../design/model-card.tsx";
import { PathField } from "../design/path-field.tsx";
import { Popup } from "../design/popup.tsx";
import { ProgressBar } from "../design/progress-bar.tsx";
import { Segments } from "../design/segments.tsx";
import { TextField } from "../design/text-field.tsx";
import { DROP } from "./inputs.tsx";

const press = () => {};
const asked = () => new URLSearchParams(window.location.search).get("open");

const COLUMNS = [
  [
    { group: "Last used", rows: [["Fast · KUIELab", "Vocals, instrumental · 15 MB"]] },
    { group: "Presets", rows: [["Best · Mel-Band Roformer", "Vocals, instrumental · 458 MB"]] },
  ],
  [
    {
      group: "MDX-Net",
      rows: [
        ["Voc FT", "Vocals, instrumental · 67 MB"],
        ["Inst HQ 5", "Instrumental, vocals · 59 MB"],
        ["Karaoke 2", "Instrumental, vocals · 53 MB"],
        ["Reverb HQ · FoxJoy", "Reverb, no reverb · 67 MB"],
        ["KUIELab Drums", "Drums, no drums · 30 MB"],
        ["KUIELab Bass", "Bass, no bass · 30 MB"],
      ],
    },
  ],
  [
    {
      group: "VR",
      rows: [
        ["Karaoke 6 HP", "Instrumental, vocals · 127 MB"],
        ["De-Echo Normal", "No echo, echo · 127 MB"],
        ["DeNoise Lite", "Noise, no noise · 18 MB"],
        ["Wind Instruments 17 HP", "No woodwinds, woodwinds · 224 MB"],
      ],
    },
  ],
];
const ON_DISK = new Set(["Best · Mel-Band Roformer", "Karaoke 6 HP", "DeNoise Lite"]);

function AddSongs() {
  return (
    <>
      <DropZone {...DROP} onBrowse={press} />
      <TextField label="Song link" type="url" placeholder="Paste a link" />
      <div className="gallery-column">
        <FileCard name="Glass Harbor" onRemove={press} />
        <FileCard name="North Window" onRemove={press} />
      </div>
      <Button tone="black">Add 2 songs</Button>
    </>
  );
}

function ChooseModel() {
  return (
    <Columns>
      {COLUMNS.map((column) => (
        <Fragment key={column[0].group}>
          {column.map(({ group, rows }) => (
            <Fragment key={group}>
              <Heading level="section">{group}</Heading>
              {rows.map(([name, sub]) => {
                const selected = name === "Fast · KUIELab";
                const icon = ON_DISK.has(name) ? "trash" : "download";
                const label = `${icon === "trash" ? "Remove" : "Download"} ${name}`;
                return (
                  <ModelCard
                    key={name}
                    name={name}
                    sub={sub}
                    selected={selected}
                    action={selected ? undefined : { icon, label, onClick: press }}
                    onPick={press}
                  />
                );
              })}
            </Fragment>
          ))}
        </Fragment>
      ))}
    </Columns>
  );
}

export function DialogStates() {
  const [shown, setShown] = useState(asked);
  const close = () => setShown(null);
  return (
    <>
      <div className="gallery-states">
        <Button tone="black" onClick={() => setShown("white")}>
          White, narrow
        </Button>
        <Button tone="black" onClick={() => setShown("yellow")}>
          Yellow, wide
        </Button>
        <Button tone="black" onClick={() => setShown("locked")}>
          Locked
        </Button>
      </div>
      {shown === "white" && (
        <Dialog title="Add songs" tone="white" size="narrow" onClose={close}>
          <AddSongs />
        </Dialog>
      )}
      {shown === "yellow" && (
        <Dialog title="Choose a model" tone="yellow" size="wide" onClose={close}>
          <ChooseModel />
        </Dialog>
      )}
      {shown === "locked" && (
        <Dialog title="Clear cache?" tone="white" size="narrow" locked onClose={close}>
          <Button tone="black" disabled>
            Clear cache
          </Button>
          {/* A locked dialog has no way out of its own. */}
          <Button tone="quiet" onClick={close}>
            Unlock
          </Button>
        </Dialog>
      )}
    </>
  );
}

function ExportChoices({ saving }: { saving: boolean }) {
  const [what, setWhat] = useState("Separate stems");
  const [format, setFormat] = useState("M4A");
  return (
    <>
      <Heading level="section">Save</Heading>
      <Segments label="Save" options={["Separate stems", "One mixed file"]} value={what} onPick={setWhat} />
      <Heading level="section">Format</Heading>
      <Segments label="Format" options={["WAV", "FLAC", "MP3", "M4A"]} value={format} onPick={setFormat} />
      <Heading level="section">To</Heading>
      <PathField text="Music\Stems\Midnight Drive" onBrowse={press} />
      {saving ? <ProgressBar label="Saving" tone="saving" value={0.6} /> : <Button tone="black">Save</Button>}
    </>
  );
}

export function PopupStates() {
  const [open, setOpen] = useState(() => asked() === "popup" || asked() === "saving");
  return (
    <div className="gallery-popup-room">
      <Card tone="bar" className="gallery-footer">
        <Button tone="black" icon="download" aria-expanded={open} onClick={() => setOpen(!open)}>
          Export
        </Button>
        {open && (
          <Popup title="Export" onClose={() => setOpen(false)}>
            <ExportChoices saving={asked() === "saving"} />
          </Popup>
        )}
      </Card>
    </div>
  );
}
