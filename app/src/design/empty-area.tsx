// A quiet line that says what to do where there is nothing to show yet.

import "./base.css";
import "./empty-area.css";

interface EmptyAreaProps {
  title: string;
}

export function EmptyArea({ title }: EmptyAreaProps) {
  return <p className="ui-empty-area">{title}</p>;
}
