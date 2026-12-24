// A one-line text input. Its name is read out, not shown.

import type { ComponentProps } from "react";
import "./base.css";
import "./text-field.css";

interface TextFieldProps extends ComponentProps<"input"> {
  /** The accessible name. */
  label: string;
  /** A few words on why the text is not taken, shown at the field's end. */
  error?: string;
}

export function TextField({ label, error, ...input }: TextFieldProps) {
  return (
    <div className="ui-text-field-box">
      <input
        type="text"
        {...input}
        className="ui-text-field"
        aria-label={label}
        aria-invalid={error ? true : undefined}
      />
      {error && (
        <span className="ui-text-field-error" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
