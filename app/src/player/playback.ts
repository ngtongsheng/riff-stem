// The player's audio graph: a buffer source and a gain for each stem. All sources start at the same context time, so
// the stems stay aligned. A source plays only once, so every start makes new ones.

/** Time for every source to be set up before the first one sounds. */
const START_DELAY = 0.02;

export type Playback = ReturnType<typeof createPlayback>;

/** `onEnd` is called when the song has played to its end, after which it stands at the start again. */
export function createPlayback(context: AudioContext, stems: readonly AudioBuffer[], onEnd: () => void) {
  const duration = Math.max(0, ...stems.map((stem) => stem.duration));
  const longest = stems.findIndex((stem) => stem.duration === duration);
  const gains = stems.map(() => {
    const gain = context.createGain();
    gain.connect(context.destination);
    return gain;
  });
  let sources: AudioBufferSourceNode[] = [];
  /** Where the song stands while paused, and where it started from while playing. */
  let offset = 0;
  let startedAt = 0;

  const isPlaying = () => sources.length > 0;

  const position = () =>
    isPlaying() ? Math.min(duration, offset + Math.max(0, context.currentTime - startedAt)) : offset;

  const stop = () => {
    for (const source of sources) {
      source.onended = null;
      source.stop();
      source.disconnect();
    }
    sources = [];
  };

  const start = () => {
    startedAt = context.currentTime + START_DELAY;
    sources = stems.map((stem, at) => {
      const source = context.createBufferSource();
      source.buffer = stem;
      source.connect(gains[at]);
      source.start(startedAt, offset);
      return source;
    });
    sources[longest].onended = () => {
      stop();
      offset = 0;
      onEnd();
    };
  };

  return {
    duration,
    isPlaying,
    position,
    play() {
      if (isPlaying()) return;
      // Suspended when the webview has seen no press yet.
      void context.resume();
      if (offset >= duration) offset = 0;
      start();
    },
    pause() {
      offset = position();
      stop();
    },
    seek(to: number) {
      const playing = isPlaying();
      stop();
      offset = Math.min(duration, Math.max(0, to));
      if (playing) start();
    },
    /** One gain per stem, in their order. */
    setGains(values: readonly number[]) {
      for (const [at, gain] of gains.entries()) gain.gain.value = values[at] ?? 0;
    },
    /** Stops and frees everything; the playback is of no use afterwards. */
    close() {
      stop();
      return context.close();
    },
  };
}
