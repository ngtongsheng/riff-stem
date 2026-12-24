// The audio of one done song: read and decoded when the player opens, and freed when it is left.

import { useEffect, useState } from "react";
import { readStem } from "../api.ts";
import { WAVEFORM_BARS } from "../design/waveform.tsx";
import { songPeaks } from "../player/peaks.ts";
import { createPlayback, type Playback } from "../player/playback.ts";

/** `stems` and `gains` go by the same index; the stems are those of the first render. */
export function usePlayer(id: number, stems: readonly string[], gains: readonly number[]) {
  // The song is a new object with every state, and its audio is not to be read again.
  const [names] = useState(stems);
  const [loaded, setLoaded] = useState<{ playback: Playback; peaks: number[][] }>();
  const [position, setPosition] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    const context = new AudioContext();
    let gone = false;
    let playback: Playback | undefined;
    const decode = async (stem: string) => {
      const bytes = await readStem(id, stem);
      return context.decodeAudioData(bytes).catch(() => {
        throw `cannot read the ${stem} stem: it is not audio that can be played`;
      });
    };
    Promise.all(names.map(decode)).then(
      (buffers) => {
        if (gone) return;
        playback = createPlayback(context, buffers, () => {
          setPlaying(false);
          setPosition(0);
        });
        setLoaded({ playback, peaks: songPeaks(buffers, WAVEFORM_BARS) });
      },
      (reason: unknown) => {
        if (!gone) setError(String(reason));
      },
    );
    return () => {
      gone = true;
      if (playback) playback.close();
      else context.close();
    };
  }, [id, names]);

  useEffect(() => {
    loaded?.playback.setGains(gains);
  }, [loaded, gains]);

  useEffect(() => {
    if (!playing || !loaded) return;
    let frame = requestAnimationFrame(function follow() {
      setPosition(loaded.playback.position());
      frame = requestAnimationFrame(follow);
    });
    return () => cancelAnimationFrame(frame);
  }, [playing, loaded]);

  /** Runs `change` and shows where it left the playback. */
  const control = (change: (playback: Playback) => void) => {
    if (!loaded) return;
    change(loaded.playback);
    setPlaying(loaded.playback.isPlaying());
    setPosition(loaded.playback.position());
  };

  return {
    ready: loaded !== undefined,
    error,
    peaks: loaded?.peaks,
    duration: loaded?.playback.duration ?? 0,
    position,
    playing,
    toggle: () => control((playback) => (playback.isPlaying() ? playback.pause() : playback.play())),
    seek: (to: number) => control((playback) => playback.seek(to)),
  };
}
