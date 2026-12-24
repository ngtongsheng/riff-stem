// Every design part in every state, one section at a time: `gallery.html?section=Badge`. Vite only; it is not part of
// the build and reaches no backend.

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { FOUNDATIONS } from "./foundations.tsx";
import { PARTS } from "./parts.ts";
import "../design/base.css";
import "./gallery.css";

const SECTIONS = { ...FOUNDATIONS, ...PARTS };
const names = Object.keys(SECTIONS) as (keyof typeof SECTIONS)[];

const asked = new URLSearchParams(window.location.search).get("section");
const current = names.find((name) => name === asked) ?? names[0];
const Section = SECTIONS[current];

function Gallery() {
  return (
    <>
      <nav className="gallery-nav">
        {names.map((name) => (
          <a key={name} href={`?section=${name}`} aria-current={name === current && "page"}>
            {name}
          </a>
        ))}
      </nav>
      <main className="gallery-main">
        <h1>{current}</h1>
        <Section />
      </main>
    </>
  );
}

const root = document.getElementById("root");
if (!root) throw new Error("gallery.html has no #root element");
createRoot(root).render(
  <StrictMode>
    <Gallery />
  </StrictMode>,
);
