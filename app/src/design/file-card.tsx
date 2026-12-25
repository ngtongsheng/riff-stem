// A chosen file, with a button that takes it off the list.

import { IconButton } from "./icon-button.tsx";
import "./base.css";
import "./file-card.css";

interface FileCardProps {
  name: string;
  onRemove: () => void;
}

export function FileCard({ name, onRemove }: FileCardProps) {
  return (
    <div className="ui-file-card">
      <span title={name}>{name}</span>
      <IconButton icon="close" label={`Remove ${name}`} size="small" onClick={onRemove} />
    </div>
  );
}
