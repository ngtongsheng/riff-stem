// A model by name and size. In the list it is picked, downloaded or removed; on the main screen it opens that list.

import { Button, Icon, Stack } from "@ngtongsheng/design-system";
import { useId } from "react";
import { classNames } from "./class-names.ts";
import { DownloadBar } from "./download-bar.tsx";
import "./base.css";
import "./model-card.css";

interface ModelCardProps {
  name: string;
  /** Stems and size, such as "Vocals, instrumental · 15 MB". */
  sub: string;
  selected?: boolean;
  /** Set while its files are downloading; a bar takes the sub line's place. `value` is 0 to 1, left out while unknown. */
  download?: { value?: number };
  /** The button at the right. */
  action?: { icon: "download" | "trash"; label: string; onClick: () => void };
  /** A chevron: a press opens the list of models. */
  opens?: boolean;
  onPick: () => void;
}

export function ModelCard({ name, sub, selected, download, action, opens, onPick }: ModelCardProps) {
  const subId = useId();
  return (
    <Stack
      direction="row"
      gap={8}
      align="center"
      className={classNames(
        "ui-model-card",
        selected && "ui-model-card-selected",
        action && "ui-model-card-with-action",
      )}
    >
      <span className="ui-model-card-text">
        <button
          type="button"
          className="ui-model-card-pick"
          aria-current={selected && !opens ? true : undefined}
          aria-describedby={download ? undefined : subId}
          onClick={onPick}
        >
          {name}
        </button>
        <span className="ui-model-card-sub">
          {download ? (
            <DownloadBar label={`Downloading ${name}`} value={download.value} />
          ) : (
            <span id={subId}>{sub}</span>
          )}
        </span>
      </span>
      {action && (
        <Button iconOnly size="small" tone="white" icon={action.icon} label={action.label} onClick={action.onClick} />
      )}
      {opens && <Icon name="chevron-right" size={18} />}
    </Stack>
  );
}
