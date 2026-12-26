// The export popup, filled as on the boards. `&open=popup` or `saving` opens it on load, for pictures.

import { Button, Card, Heading, ProgressBar, Segments, Stack } from "@ngtongsheng/design-system";
import { useState } from "react";
import { PathField } from "../design/path-field.tsx";
import { Popup } from "../design/popup.tsx";
import "../components/player.css";

const press = () => {};
const asked = () => new URLSearchParams(window.location.search).get("open");

const KINDS = [
  { id: "separate", label: "Separate stems" },
  { id: "mix", label: "One mixed file" },
];
const FORMATS = ["WAV", "FLAC", "MP3", "M4A"].map((id) => ({ id, label: id }));

function ExportChoices({ saving }: { saving: boolean }) {
  const [what, setWhat] = useState("separate");
  const [format, setFormat] = useState("M4A");
  return (
    <>
      <Heading level={3} size="body">
        Save
      </Heading>
      <Segments label="Save" options={KINDS} value={what} onPick={setWhat} />
      <Heading level={3} size="body">
        Format
      </Heading>
      <Segments label="Format" options={FORMATS} value={format} onPick={setFormat} />
      <Heading level={3} size="body">
        To
      </Heading>
      <PathField text="Music\Stems\Midnight Drive" onBrowse={press} />
      {saving ? (
        <Stack direction="row" gap={8} align="center" className="player-saving">
          <ProgressBar label="Saving" tone="saving" value={0.6} />
        </Stack>
      ) : (
        <Button label="Save" wide />
      )}
    </>
  );
}

export function PopupStates() {
  const [open, setOpen] = useState(() => asked() === "popup" || asked() === "saving");
  return (
    <div className="gallery-popup-room">
      <div className="player-bar gallery-footer">
        <Card>
          <Stack direction="row" gap={16} className="gallery-footer-row">
            <Button label="Export" icon="download" aria-expanded={open} onClick={() => setOpen(!open)} />
            {open && (
              <Popup title="Export" onClose={() => setOpen(false)}>
                <ExportChoices saving={asked() === "saving"} />
              </Popup>
            )}
          </Stack>
        </Card>
      </div>
    </div>
  );
}
