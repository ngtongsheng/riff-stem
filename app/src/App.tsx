// The main window: the top bar over the queue (two columns) and the split settings (one).

import { useState } from "react";
import { AddSongs } from "./components/add-songs.tsx";
import { Queue } from "./components/queue.tsx";
import { SplitSettingsCard } from "./components/split-settings.tsx";
import { TopBar } from "./components/top-bar.tsx";
import { useBackend } from "./components/use-backend.ts";
import { useFileDrop } from "./components/use-file-drop.ts";
import "./app.css";

export default function App() {
  const { state, models, error, run, add, changeSplit } = useBackend();
  const [adding, setAdding] = useState(false);
  // While "Add songs" is open, a drop goes to its list instead.
  useFileDrop(adding ? null : (paths) => add(paths, []));

  return (
    <div className="app" data-tauri-drag-region>
      {/* The main screen is the only one so far, so there is nowhere to go back from. */}
      <TopBar onHome={() => {}} />
      <main className="app-columns" data-tauri-drag-region>
        {state && (
          <>
            <Queue state={state} error={error} run={run} onAddSongs={() => setAdding(true)} />
            <SplitSettingsCard state={state} models={models} onChange={changeSplit} run={run} />
          </>
        )}
      </main>
      {adding && <AddSongs onAdd={add} onClose={() => setAdding(false)} run={run} />}
    </div>
  );
}
