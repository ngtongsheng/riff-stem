# Design rules

Read before any change in `app/`. Stem is built from
[`@ngtongsheng/design-system`](https://ngtongsheng.github.io/design-system/): the frame of the window, buttons, cards,
dialogs, fields, switches, segmented controls, sliders, badges, progress bars, notices, icons, type, space and corners
are the library's, and so are their rules. This file holds only what is Stem's own. How Stem's own parts are written,
and how pictures are made, is in [`app-standard.md`](app-standard.md).

## Principles
- A song's state shows as a picture: a badge of fixed width and a progress bar. No percentages, no times, no captions.
- Colour means state or stem, by the map below. Grounds and bars are else neutral.
- One main action per card, black. The round play buttons, in a queue row and in the player, are quiet.
- On a coloured card every button is white, "Clear cache" too. Red is only the last answer of the question
  "Clear cache?".
- A control that cannot act yet is grey, not hidden.
- Light only.

| What | Colour |
|---|---|
| Ready | grey |
| Downloading a song or a model | yellow |
| Splitting | blue |
| Done, a saved export | green |
| Failed | coral |
| A warning, such as the CPU used instead of the card | yellow |
| Stem lanes and "Keep stems", by the stem's place in the model | yellow, then green |
| Settings: the graphics card, the disk | blue, coral |
| "Choose a model" | yellow |

## Tokens
The library's [tokens](https://github.com/ngtongsheng/design-system/blob/main/src/tokens/tokens.css), and what it has no
token for, in `app/src/design/tokens.css`:

| Token | For |
|---|---|
| `--wave-faded` | the part of a waveform that has not played |
| `--drop-edge` | the dashed edge of the drop zone |
| `--wash-faint`, `--wash-strong`, `--wash-thin` | white over a colour: a model card that is not picked, the size tiles |
| `--wash-veil` | the ground of a waveform |
| `--opacity-off` | a stem or lane that is left out |

## Parts
Only the parts that the library does not have, in `app/src/design/`. Every one is in the gallery (`app/gallery.html`).

| Job | Part | Main props |
|---|---|---|
| Short text on a row of controls | `Caption` | `tone`: strong, soft |
| A download's progress, yellow | `DownloadBar` | `label`, `value` 0 to 1, left out while unknown |
| Drop or browse for songs | `DropZone` | `title`, `hint`, `over`, `roomy`, `onBrowse` |
| Where there is nothing yet | `EmptyArea` | `title` |
| Name, hint and value over any control | `Field` | `label`, `hint`, `text` |
| A card's large figure | `Figure` | `text`, `hint` |
| A chosen file | `FileCard` | `name`, `onRemove` |
| Card title, section name | `Heading` | `level`: page, section |
| Slider with name and value | `LabelledSlider` | `hint` or `row` (side by side), and the library's `Slider` props |
| A stem in the player | `Lane` | `name`, `tone`, `buttons`, `volume`, the waveform |
| Mute, solo | `LaneButton` | `letter`: M, S; `label`, `on`, `onFlip` |
| Graphics memory as blocks, with legend; fills the height left | `MemoryBlocks` | `totalGb`, `inUseGb`, `limitGb` (null for none) |
| A model; the main screen's model button | `ModelCard` | `name`, `sub`, `selected`, `download`, `action`, `opens`, `onPick` |
| A sentence or two | `Paragraph` | one string, wraps |
| Folder with Browse or Change | `PathField` | `text`, `onBrowse`, `action`, `tone`: white |
| Window above its button, the app still usable; mount to open, in the positioned box that holds the button | `Popup` | `title` (only read out), `onClose` |
| Part of a card that scrolls | `ScrollArea` | |
| A setting and its control | `SettingRow` | `label`, `hint`, the control |
| Three parts of a whole, sized by share; fills the height left | `SizeTiles` | `tiles`: three of `name`, `text`, `size` |
| A song in the queue | `SongRow` | `name`, `play`, `badge`, `progress` or `reason`, `remove` |
| Keep a stem | `StemToggle` | `name`, `tone`: yellow, green; `on`, `onFlip` |
| Info note | `Tooltip` | `text`, `label`, `open` (for pictures) |
| A stem's picture | `Waveform` | `peaks`, `played` 0 to 1, `faded` |

Not parts: `base.css` (the library's page plus Stem's; each part imports it), `class-names.ts`, `lane-tone.ts`,
`memory-grid.ts`, `tile-ranks.ts`.

Where a line may be long and has room (a failed model download, a failed export), the library's `Message`. In the
bar-like places (queue head, Settings head, player) a one-line `Notice`, through `components/notice-line.tsx`, which
puts its whole text in a tooltip.

"Stem" in the bar is the `h1`; a screen's title is an `h2`, a section of a card an `h3`.

## Do not
- No generic AI look: no purple gradients, no glass blur, no emoji as icons.
- No own part for what a library part does. A fault in a library part is fixed in the library.
- No style on a `ds-` class, no margin for space (`Stack` and `Grid` have `gap`), no colour outside `tokens.css`.
- No new state of a part before the gallery shows it.
