// A folder, such as where files go, as one button that picks another.

import { classNames } from "./class-names.ts";
import "./base.css";
import "./path-field.css";

interface PathFieldProps {
  /** Such as "Save to Music\Stems". */
  text: string;
  onBrowse: () => void;
  /** What the press is called. */
  action?: "Browse" | "Change";
  /** For one on a coloured card. */
  tone?: "white";
}

export function PathField({ text, onBrowse, action = "Browse", tone }: PathFieldProps) {
  return (
    <button
      type="button"
      className={classNames("ui-path-field", tone && `ui-path-field-${tone}`)}
      title={text}
      onClick={onBrowse}
    >
      <span className="ui-path-field-text">{text}</span>
      <span>{action}</span>
    </button>
  );
}
