// Which stems to keep. `null` keeps all, as the backend has it.

export const isKept = (kept: readonly string[] | null, stem: string) => kept === null || kept.includes(stem);

/** `kept` with `stem` flipped, in the model's order. The last stem kept stays on. */
export function toggleStem(all: readonly string[], kept: string[] | null, stem: string): string[] | null {
  const next = all.filter((name) => isKept(kept, name) !== (name === stem));
  if (next.length === 0) return kept;
  return next.length === all.length ? null : next;
}
