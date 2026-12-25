// A done song: a lane per stem, and the bar that plays them.

import { Button, Card, Slider, Stack } from "@ngtongsheng/design-system";
import { useState } from "react";
import type { CatalogModel, ExportChoice, Song } from "../api.ts";
import { Caption } from "../design/caption.tsx";
import { Heading } from "../design/heading.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { Lane } from "../design/lane.tsx";
import { LaneButton } from "../design/lane-button.tsx";
import { laneTone } from "../design/lane-tone.ts";
import { Waveform } from "../design/waveform.tsx";
import { isAudible, type LaneSetting, laneGains, NEW_LANE } from "../player/levels.ts";
import { timeText } from "../player/time-text.ts";
import { ExportPopup } from "./export-popup.tsx";
import { NoticeLine } from "./notice-line.tsx";
import { ScreenHead } from "./screen-head.tsx";
import type { Exports } from "./use-exports.ts";
import { usePlayer } from "./use-player.ts";
import "./player.css";

interface PlayerProps {
  song: Extract<Song, { state: "done" }>;
  /** The model the song was split with, once the catalog is there. */
  model?: CatalogModel;
  exports: Exports;
  lastExport: ExportChoice;
  onBack: () => void;
  onSplitAgain: () => void;
}

export function Player({ song, model, exports, lastExport, onBack, onSplitAgain }: PlayerProps) {
  const [lanes, setLanes] = useState(() => song.stems.map(() => NEW_LANE));
  const gains = laneGains(lanes);
  const { ready, error, peaks, duration, position, playing, toggle, seek } = usePlayer(song.id, song.stems, gains);

  const change = (index: number, setting: Partial<LaneSetting>) =>
    setLanes((current) => current.map((lane, at) => (at === index ? { ...lane, ...setting } : lane)));

  // The catalog has the lanes' names and order.
  const stems = (model?.stems ?? song.stems.map((name) => ({ name, label: name })))
    .map((stem, place) => ({ ...stem, tone: laneTone(place) }))
    .filter((stem) => song.stems.includes(stem.name));

  return (
    <Stack gap={16} className="app-screen">
      <ScreenHead onBack={onBack}>
        <div className="player-title">
          <Heading level="page">{song.name}</Heading>
        </div>
        <Caption tone="strong">{model?.name ?? song.model}</Caption>
        <Button label="Split again with another model" tone="quiet" size="small" onClick={onSplitAgain} />
      </ScreenHead>
      <Stack gap={16} className="player-body">
        <Stack gap={8} className="player-lanes">
          {error ? (
            <NoticeLine tone="failed" text={error} />
          ) : (
            stems.map(({ name, label, tone }) => {
              const index = song.stems.indexOf(name);
              const lane = lanes[index];
              return (
                <Lane
                  key={name}
                  name={label}
                  tone={tone}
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
                      label="Volume"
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
        </Stack>
        {/* The Export popup stands above this box. */}
        <div className="player-bar">
          <Card>
            <Stack direction="row" gap={16} align="center">
              <Button
                iconOnly
                tone="quiet"
                icon={playing ? "pause" : "play"}
                label={playing ? "Pause" : "Play"}
                disabled={!ready}
                onClick={toggle}
              />
              <Caption tone="strong">{timeText(position)}</Caption>
              <Slider
                label="Position"
                max={duration}
                step="any"
                value={position}
                text={timeText(position)}
                disabled={!ready}
                onChange={seek}
              />
              <Caption tone="soft">{timeText(duration)}</Caption>
              <ExportPopup song={song} exports={exports} gains={gains} last={lastExport} disabled={!ready} />
            </Stack>
          </Card>
        </div>
      </Stack>
    </Stack>
  );
}
