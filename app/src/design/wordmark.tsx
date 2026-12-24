// The app's name in the top bar. A press goes back to the main screen.

import "./base.css";
import "./wordmark.css";

interface WordmarkProps {
  onClick: () => void;
}

export function Wordmark({ onClick }: WordmarkProps) {
  return (
    <button type="button" className="ui-wordmark" aria-label="Stem home" onClick={onClick}>
      Stem
    </button>
  );
}
