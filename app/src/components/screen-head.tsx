// The row over a screen that is opened from the main one: Back, then the screen's title and what stands beside it.

import { Button, Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";

interface ScreenHeadProps {
  onBack: () => void;
  children: ReactNode;
}

export function ScreenHead({ onBack, children }: ScreenHeadProps) {
  return (
    <Stack direction="row" gap={8} align="center">
      <Button iconOnly size="small" tone="quiet" icon="back" label="Back" onClick={onBack} />
      {children}
    </Stack>
  );
}
