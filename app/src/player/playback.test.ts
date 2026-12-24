import { describe, expect, it, vi } from "vitest";
import { createPlayback } from "./playback.ts";

class FakeSource {
  buffer: unknown = null;
  onended: (() => void) | null = null;
  started: [when: number, offset: number] | null = null;
  stopped = false;
  connect() {}
  disconnect() {}
  start(when: number, offset: number) {
    this.started = [when, offset];
  }
  stop() {
    this.stopped = true;
  }
}

function setUp(...durations: number[]) {
  const sources: FakeSource[] = [];
  const gains: { gain: { value: number }; connect: () => void }[] = [];
  const context = {
    currentTime: 5,
    destination: {},
    resume: vi.fn(async () => {}),
    close: vi.fn(async () => {}),
    createGain() {
      const gain = { gain: { value: 1 }, connect() {} };
      gains.push(gain);
      return gain;
    },
    createBufferSource() {
      const source = new FakeSource();
      sources.push(source);
      return source;
    },
  };
  const onEnd = vi.fn();
  const stems = durations.map((duration) => ({ duration }) as AudioBuffer);
  const playback = createPlayback(context as unknown as AudioContext, stems, onEnd);
  /** The sources that sound. */
  const live = () => sources.filter((source) => !source.stopped);
  /** Moves the clock to `seconds` after the last start. */
  const pass = (seconds: number) => {
    context.currentTime = (live()[0]?.started?.[0] ?? context.currentTime) + seconds;
  };
  return { playback, context, gains, live, pass, onEnd };
}

describe("createPlayback", () => {
  it("starts one source per stem at the same time and place", () => {
    const { playback, live, pass } = setUp(100, 90);
    playback.play();
    const [first, second] = live().map((source) => source.started);
    expect(live()).toHaveLength(2);
    expect(first).toEqual(second);
    expect(first?.[1]).toBe(0);
    pass(12);
    expect(playback.position()).toBeCloseTo(12);
  });

  it("keeps the place over a pause and goes on from it", () => {
    const { playback, live, pass, context } = setUp(100, 100);
    playback.play();
    pass(10);
    playback.pause();
    context.currentTime += 60;
    expect(live()).toHaveLength(0);
    expect(playback.position()).toBeCloseTo(10);
    playback.play();
    expect(live().map((source) => source.started?.[1])).toEqual([expect.closeTo(10), expect.closeTo(10)]);
  });

  it("restarts at the new place on a seek, and only moves while paused", () => {
    const { playback, live } = setUp(100, 100);
    playback.seek(30);
    expect(live()).toHaveLength(0);
    expect(playback.position()).toBe(30);
    playback.play();
    playback.seek(70);
    expect(live().map((source) => source.started?.[1])).toEqual([70, 70]);
    playback.seek(500);
    expect(playback.position()).toBe(100);
  });

  it("goes back to the start when the longest stem ends", () => {
    const { playback, live, onEnd } = setUp(90, 100);
    playback.play();
    const [shorter, longer] = live();
    expect(shorter.onended).toBeNull();
    longer.onended?.();
    expect(onEnd).toHaveBeenCalledOnce();
    expect(playback.isPlaying()).toBe(false);
    expect(playback.position()).toBe(0);
    expect(live()).toHaveLength(0);
  });

  it("plays from the start again after a seek to the end", () => {
    const { playback, live } = setUp(100);
    playback.seek(100);
    playback.play();
    expect(live()[0].started?.[1]).toBe(0);
  });

  it("gives each stem its gain", () => {
    const { playback, gains } = setUp(100, 100);
    playback.setGains([0.8, 0]);
    expect(gains.map((node) => node.gain.value)).toEqual([0.8, 0]);
  });

  it("stops the sources and closes the context when closed", async () => {
    const { playback, live, context, onEnd } = setUp(100, 100);
    playback.play();
    const sources = live();
    await playback.close();
    expect(sources.every((source) => source.stopped && source.onended === null)).toBe(true);
    expect(context.close).toHaveBeenCalledOnce();
    expect(onEnd).not.toHaveBeenCalled();
  });
});
