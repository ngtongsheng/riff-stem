// A chosen file, with a button that takes it off the list.

import { Button, Stack } from "@ngtongsheng/design-system";
import "./base.css";
import "./file-card.css";

interface FileCardProps {
  name: string;
  onRemove: () => void;
}

export function FileCard({ name, onRemove }: FileCardProps) {
  return (
    <Stack direction="row" gap={8} align="center" className="ui-file-card">
      <span title={name}>{name}</span>
      <Button iconOnly size="small" tone="quiet" icon="close" label={`Remove ${name}`} onClick={onRemove} />
    </Stack>
  );
}
