// Where songs are dropped, and a button that browses for them.

import { Icon, Stack } from "@ngtongsheng/design-system";
import { classNames } from "./class-names.ts";
import "./base.css";
import "./drop-zone.css";

interface DropZoneProps {
  title: string;
  /** The formats taken. */
  hint: string;
  /** Files are held over it. The window reports that, not this element: Tauri takes the drag events. */
  over?: boolean;
  /** Taller, while nothing is chosen yet. */
  roomy?: boolean;
  onBrowse: () => void;
}

export function DropZone({ title, hint, over, roomy, onBrowse }: DropZoneProps) {
  return (
    <button
      type="button"
      className={classNames("ui-drop-zone", over && "ui-drop-zone-over", roomy && "ui-drop-zone-roomy")}
      onClick={onBrowse}
    >
      <Stack as="span" gap={8} align="center">
        <Icon name="upload" size={30} />
        <span className="ui-drop-zone-title">{title}</span>
        <span className="ui-drop-zone-hint">{hint}</span>
      </Stack>
    </button>
  );
}
