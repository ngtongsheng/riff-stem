// A setting under its name, with an optional tooltip and current value on the name's line.

import type { ReactNode } from "react";
import { Tooltip } from "./tooltip.tsx";
import "./base.css";
import "./field.css";

interface FieldProps {
  name: string;
  tooltip?: string;
  /** Shown at the right of the name. */
  value?: ReactNode;
  children: ReactNode;
}

export function Field({ name, tooltip, value, children }: FieldProps) {
  return (
    <div className="ui-field">
      <div className="ui-field-head">
        <span>
          {name}
          {tooltip && <Tooltip text={tooltip} label={`About ${name}`} />}
        </span>
        {value !== undefined && <span>{value}</span>}
      </div>
      {children}
    </div>
  );
}
