// A done song: a lane per stem, and the bar that plays them.

import { useState } from "react";
import type { CatalogModel, ExportChoice, Song } from "../api.ts";
import { Button } from "../design/button.tsx";
import { Caption } from "../design/caption.tsx";
import { Card } from "../design/card.tsx";
import { Heading } from "../design/heading.tsx";
import { IconButton } from "../design/icon-button.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { Lane } from "../design/lane.tsx";
import { LaneButton } from "../design/lane-button.tsx";
import { Notice } from "../design/notice.tsx";
import { PlayButton } from "../design/play-button.tsx";
import { Slider } from "../design/slider.tsx";
import { Waveform } from "../design/waveform.tsx";
import { isAudible, type LaneSetting, laneGains, NEW_LANE } from "../player/levels.ts";
import { timeText } from "../player/time-text.ts";
import { ExportPopup } from "./export-popup.tsx";
import { usePlayer } from "./use-player.ts";
import "./player.css";

interface PlayerProps {
  song: Extract<Song, { state: "done" }>;
  /** The model the song was split with, once the catalog is there. */
  model?: CatalogModel;
  lastExport: ExportChoice;
  onBack: () => void;
  onSplitAgain: () => void;
}

export function Player({ song, model, lastExport, onBack, onSplitAgain }: PlayerProps) {
  const [lanes, setLanes] = useState(() => song.stems.map(() => NEW_LANE));
  const gains = laneGains(lanes);
  const { ready, error, peaks, duration, position, playing, toggle, seek } = usePlayer(song.id, song.stems, gains);

  const change = (index: number, setting: Partial<LaneSetting>) =>
    setLanes((current) => current.map((lane, at) => (at === index ? { ...lane, ...setting } : lane)));

  // The catalog has the lanes' names and order.
  const stems =
    model?.stems.filter((stem) => song.stems.includes(stem.name)) ?? song.stems.map((name) => ({ name, label: name }));

  return (
    <main className="player">
      <div className="player-head" data-tauri-drag-region>
        <IconButton tone="quiet" icon="arrow-left" label="Back" onClick={onBack} />
        <div className="player-title" data-tauri-drag-region>
          <Heading level="page">{song.name}</Heading>
        </div>
        <Caption tone="strong">{model?.name ?? song.model}</Caption>
        <Button tone="quiet" onClick={onSplitAgain}>
          Split again with another model
        </Button>
      </div>
      <div className="player-lanes">
        {error ? (
          <Notice tone="error">{error}</Notice>
        ) : (
          stems.map(({ name, label }, place) => {
            const index = song.stems.indexOf(name);
            const lane = lanes[index];
            return (
              <Lane
                key={name}
                name={label}
                tone={place % 2 === 0 ? "yellow" : "green"}
                buttons={
                  <>
                    <LaneButton
                      letter="M"
                      label={`Mute ${label}`}
                      on={lane.muted}
                      onFlip={() => change(index, { muted: !lane.muted })}
                    />
                    <LaneButton
                      letter="S"
                      label={`Solo ${label}`}
                      on={lane.solo}
                      onFlip={() => change(index, { solo: !lane.solo })}
                    />
                  </>
                }
                volume={
                  <LabelledSlider
                    name="Volume"
                    max={100}
                    value={lane.volume}
                    onChange={(volume) => change(index, { volume })}
                  />
                }
              >
                <Waveform
                  peaks={peaks?.[index] ?? []}
                  played={duration > 0 ? position / duration : 0}
                  faded={!isAudible(lane, lanes)}
                />
              </Lane>
            );
          })
        )}
      </div>
      <Card tone="bar" className="player-bar">
        <PlayButton playing={playing} label={playing ? "Pause" : "Play"} disabled={!ready} onClick={toggle} />
        <Caption tone="strong">{timeText(position)}</Caption>
        <Slider
          label="Position"
          max={duration}
          value={position}
          valueText={timeText(position)}
          disabled={!ready}
          onChange={seek}
        />
        <Caption tone="soft">{timeText(duration)}</Caption>
        <ExportPopup id={song.id} folder={song.folder} gains={gains} last={lastExport} disabled={!ready} />
      </Card>
    </main>
  );
}
