// Things that are pressed, and the icons on them.

import { Button } from "../design/button.tsx";
import { ICON_NAMES, Icon } from "../design/icon.tsx";
import { IconButton } from "../design/icon-button.tsx";
import { PlayButton } from "../design/play-button.tsx";
import { WindowButton } from "../design/window-button.tsx";
import { Wordmark } from "../design/wordmark.tsx";
import { State, States } from "./state.tsx";

const press = () => {};

export function IconStates() {
  return (
    <States ground="surface">
      {ICON_NAMES.map((name) => (
        <State key={name} name={name}>
          <Icon name={name} size={24} />
        </State>
      ))}
    </States>
  );
}

export function ButtonStates() {
  return (
    <>
      <States title="On the page">
        <State name="quiet, ringed, with icon">
          <Button tone="quiet" icon="settings" ringed>
            Settings
          </Button>
        </State>
      </States>
      <States title="On a card" ground="surface">
        <State name="black, with icon">
          <Button tone="black" icon="plus">
            Add songs
          </Button>
        </State>
        <State name="black, full width" width={344}>
          <Button tone="black">Split 3 songs</Button>
        </State>
        <State name="quiet, full width" width={344}>
          <Button tone="quiet">Cancel all</Button>
        </State>
        <State name="black, disabled" width={160}>
          <Button tone="black" disabled>
            Add
          </Button>
        </State>
        <State name="quiet with icon, disabled">
          <Button tone="quiet" icon="plus" disabled>
            Add songs
          </Button>
        </State>
      </States>
    </>
  );
}

export function IconButtonStates() {
  return (
    <States ground="surface">
      <State name="close, 14">
        <IconButton icon="close" label="Remove Midnight Drive" size={14} onClick={press} />
      </State>
      <State name="close, 16">
        <IconButton icon="close" label="Close" size={16} onClick={press} />
      </State>
      <State name="download">
        <IconButton icon="download" label="Download Voc FT" onClick={press} />
      </State>
      <State name="trash">
        <IconButton icon="trash" label="Remove Voc FT" onClick={press} />
      </State>
      <State name="disabled">
        <IconButton icon="trash" label="Remove Voc FT" disabled />
      </State>
      <State name="quiet, back">
        <IconButton icon="arrow-left" label="Back" tone="quiet" onClick={press} />
      </State>
    </States>
  );
}

export function WordmarkStates() {
  return (
    <States>
      <State name="name, goes home">
        <Wordmark onClick={press} />
      </State>
    </States>
  );
}

export function WindowButtonStates() {
  return (
    <States>
      <State name="minimise">
        <WindowButton icon="minimise" label="Minimise" onClick={press} />
      </State>
      <State name="maximise">
        <WindowButton icon="maximise" label="Maximise" onClick={press} />
      </State>
      <State name="close">
        <WindowButton icon="close" label="Close" onClick={press} />
      </State>
    </States>
  );
}

export function PlayButtonStates() {
  return (
    <States ground="surface">
      <State name="play">
        <PlayButton playing={false} label="Play Midnight Drive" onClick={press} />
      </State>
      <State name="pause">
        <PlayButton playing label="Pause Midnight Drive" onClick={press} />
      </State>
      <State name="disabled">
        <PlayButton playing={false} label="Play Paper Boats" disabled onClick={press} />
      </State>
    </States>
  );
}
