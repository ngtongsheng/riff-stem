// Where files go, as one button that browses for another folder.

import "./base.css";
import "./path-field.css";

interface PathFieldProps {
  /** Such as "Save to Music\Stems". */
  text: string;
  onBrowse: () => void;
}

export function PathField({ text, onBrowse }: PathFieldProps) {
  return (
    <button type="button" className="ui-path-field" title={text} onClick={onBrowse}>
      <span className="ui-path-field-text">{text}</span>
      <span>Browse</span>
    </button>
  );
}
