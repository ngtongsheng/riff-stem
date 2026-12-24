// The round button that plays a song.

import { Icon } from "./icon.tsx";
import "./base.css";
import "./play-button.css";

interface PlayButtonProps {
  playing: boolean;
  /** The accessible name, such as "Play Midnight Drive". */
  label: string;
  /** Nothing to play yet. */
  disabled?: boolean;
  onClick: () => void;
}

export function PlayButton({ playing, label, disabled, onClick }: PlayButtonProps) {
  return (
    <button type="button" className="ui-play-button" aria-label={label} disabled={disabled} onClick={onClick}>
      <Icon name={playing ? "pause" : "play"} size={playing ? 20 : 18} />
    </button>
  );
}
