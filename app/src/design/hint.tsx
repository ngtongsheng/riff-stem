// A quiet line that says what to do where there is nothing to show yet.

import "./base.css";
import "./hint.css";

interface HintProps {
  children: string;
}

export function Hint({ children }: HintProps) {
  return <p className="ui-hint">{children}</p>;
}
