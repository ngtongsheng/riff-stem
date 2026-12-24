// A one-line text input. Its name is read out, not shown.

import type { ComponentProps } from "react";
import "./base.css";
import "./text-field.css";

interface TextFieldProps extends ComponentProps<"input"> {
  /** The accessible name. */
  label: string;
}

export function TextField({ label, ...input }: TextFieldProps) {
  return <input type="text" {...input} className="ui-text-field" aria-label={label} />;
}
