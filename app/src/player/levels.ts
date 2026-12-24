// How loud each lane plays. The export's mix uses the same, so what is heard is what is saved (D14).

export interface LaneSetting {
  /** 0 to 100. */
  volume: number;
  muted: boolean;
  solo: boolean;
}

export const NEW_LANE: LaneSetting = { volume: 100, muted: false, solo: false };

/** A mute wins over a solo, and with any solo the other lanes are silent. */
export function isAudible(lane: LaneSetting, lanes: readonly LaneSetting[]) {
  return !lane.muted && (lane.solo || !lanes.some((other) => other.solo));
}

/** The gain of each lane, 0 to 1. */
export function laneGains(lanes: readonly LaneSetting[]) {
  return lanes.map((lane) => (isAudible(lane, lanes) ? lane.volume / 100 : 0));
}
