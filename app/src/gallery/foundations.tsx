// The tokens, read from tokens.css so that none is missing or out of date.

import css from "../design/tokens.css?raw";
import { State, States } from "./state.tsx";

const root = css.slice(0, css.indexOf("@media"));
const tokens = [...root.matchAll(/^\s*--([\w-]+):\s*([^;]+);/gm)].map(([, name, value]) => ({ name, value }));
const named = (...prefixes: string[]) =>
  tokens.filter(({ name }) => prefixes.some((prefix) => name.startsWith(prefix)));
const reference = (name: string) => `var(--${name})`;
const isColour = (value: string) => value.startsWith("#") || value.startsWith("rgb");

function Colours() {
  return (
    <States>
      {tokens
        .filter(({ value }) => isColour(value))
        .map(({ name, value }) => (
          <State key={name} name={`--${name} ${value}`} width={220}>
            <div className="gallery-swatch">
              <div style={{ background: reference(name) }} />
            </div>
          </State>
        ))}
    </States>
  );
}

function TypeScale() {
  return (
    <>
      <section>
        <h2>Sizes</h2>
        {named("text-").map(({ name, value }) => (
          <p key={name} className="gallery-sample">
            <code>
              --{name} {value}
            </code>
            <span style={{ fontSize: reference(name) }}>Split 3 songs</span>
          </p>
        ))}
      </section>
      <section>
        <h2>Weights</h2>
        {named("weight-").map(({ name, value }) => (
          <p key={name} className="gallery-sample">
            <code>
              --{name} {value}
            </code>
            <span style={{ fontWeight: reference(name) }}>Split 3 songs</span>
          </p>
        ))}
      </section>
    </>
  );
}

function Spacing() {
  return (
    <>
      <section>
        <h2>Gaps, padding and sizes</h2>
        {named("gap-", "pad-", "size-").map(({ name, value }) => (
          <p key={name} className="gallery-sample">
            <code>
              --{name} {value}
            </code>
            <span className="gallery-length" style={{ width: reference(name) }} />
          </p>
        ))}
      </section>
      <States title="Corners">
        {named("radius-").map(({ name, value }) => (
          <State key={name} name={`--${name} ${value}`}>
            <div className="gallery-corner" style={{ borderRadius: reference(name) }} />
          </State>
        ))}
      </States>
    </>
  );
}

export const FOUNDATIONS = { colours: Colours, type: TypeScale, spacing: Spacing };
