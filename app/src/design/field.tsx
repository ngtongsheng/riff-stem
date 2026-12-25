// A setting under its name, with an optional hint and current value on the name's line.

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
    <div className="ui-field">
      <div className="ui-field-head">
        <span>
          {label}
          {hint && <Tooltip text={hint} label={`About ${label}`} />}
        </span>
        {text !== undefined && <span>{text}</span>}
      </div>
      {children}
    </div>
  );
}
