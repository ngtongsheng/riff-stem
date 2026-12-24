// Asks before the cache is cleared, and stays until that is done.

import { Button } from "../design/button.tsx";
import { Dialog } from "../design/dialog.tsx";
import { Paragraph } from "../design/paragraph.tsx";

interface ClearCacheDialogProps {
  /** What would be freed, such as "3.1 GB". */
  size: string;
  clearing: boolean;
  onCancel: () => void;
  onClear: () => void;
}

export function ClearCacheDialog({ size, clearing, onCancel, onClear }: ClearCacheDialogProps) {
  return (
    <Dialog title="Clear cache?" tone="white" size="narrow" locked={clearing} onClose={onCancel}>
      <Paragraph>{`This deletes the models, the GPU runtime and the converter: ${size}.`}</Paragraph>
      <Paragraph>Each is downloaded again when it is needed.</Paragraph>
      <Paragraph>In the default folder this also clears them for the sstem command, which shares it.</Paragraph>
      <Paragraph>Your stems and settings stay.</Paragraph>
      <div className="settings-pair">
        <Button tone="quiet" disabled={clearing} onClick={onCancel}>
          Cancel
        </Button>
        <Button tone="black" disabled={clearing} onClick={onClear}>
          Clear cache
        </Button>
      </div>
    </Dialog>
  );
}
