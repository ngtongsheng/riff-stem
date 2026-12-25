// A setting: its name and hint at the left, its control at the right.

import { Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";
import { Tooltip } from "./tooltip.tsx";
import "./base.css";
import "./setting-row.css";

interface SettingRowProps {
  label: string;
  /** Read in a tooltip beside the name. */
  hint?: string;
  children: ReactNode;
}

export function SettingRow({ label, hint, children }: SettingRowProps) {
  return (
    <Stack direction="row" gap={8} align="center">
      <Stack as="span" direction="row" gap={8} align="center" className="ui-setting-row-label">
        {label}
        {hint && <Tooltip text={hint} label={`About ${label}`} />}
      </Stack>
      {children}
    </Stack>
  );
}
