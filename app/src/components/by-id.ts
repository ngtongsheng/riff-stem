// What is under way for songs or models, by id. A change gives a new map, as React needs.

export type ById<Id, Value> = ReadonlyMap<Id, Value>;

export const withId = <Id, Value>(map: ById<Id, Value>, id: Id, value: Value): ById<Id, Value> =>
  new Map(map).set(id, value);

export function withoutId<Id, Value>(map: ById<Id, Value>, id: Id): ById<Id, Value> {
  const rest = new Map(map);
  rest.delete(id);
  return rest;
}
