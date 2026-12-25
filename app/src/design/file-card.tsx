// A chosen file, with a button that takes it off the list.

import { Button } from "@ngtongsheng/design-system";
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
      <Button iconOnly size="small" tone="quiet" icon="close" label={`Remove ${name}`} onClick={onRemove} />
    </div>
  );
}
