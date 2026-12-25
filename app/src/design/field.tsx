// A setting under its name, with an optional hint and current value on the name's line.

import { Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";
import { Tooltip } from "./tooltip.tsx";
import "./base.css";
import "./field.css";

interface FieldProps {
  label: string;
  /** Read in a tooltip beside the name. */
  hint?: string;
  /** The current value, shown at the right of the name. */
  text?: ReactNode;
  children: ReactNode;
}

export function Field({ label, hint, text, children }: FieldProps) {
  return (
    <Stack gap={8} className="ui-field">
      <Stack direction="row" gap={8} align="center" className="ui-field-head">
        <Stack as="span" direction="row" gap={8} align="center">
          {label}
          {hint && <Tooltip text={hint} label={`About ${label}`} />}
        </Stack>
        {text !== undefined && <span>{text}</span>}
      </Stack>
      {children}
    </Stack>
  );
}
