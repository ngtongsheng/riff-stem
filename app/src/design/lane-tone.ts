const TONES = ["yellow", "green"] as const;

/** The colour of a stem's lane and of its toggle. */
export type LaneTone = (typeof TONES)[number];

/** The colour of a model's stem, by its place among all of them, so that it has the same one on every screen. */
export const laneTone = (index: number): LaneTone => TONES[index % TONES.length];
