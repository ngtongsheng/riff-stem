# Design rules

Read before any change in `app/`. The look lives in code: tokens in `app/src/design/tokens.css`, parts in
`app/src/design/`, every part in every state in the gallery (`app/gallery.html`). The code is the reference for look and
behaviour. Part names, props, token names, pictures and checks follow [`app-standard.md`](app-standard.md).

## Principles
- One main action per card, black. Every other button is grey or only an icon.
- All controls are 44 px high with 12 px corners.
- A state shows as a picture: a coloured badge of fixed width and a progress bar. No percentages, no times, no captions.
- Colour means something: it marks a status or a stem lane. Grounds and bars are neutral, but for the two cards of
  Settings.
- A control that cannot act yet is grey with `--ink-disabled`, not hidden.
- Font is Bricolage Grotesque Variable from the npm package, never a web URL.
- Reduced motion stops movement, never the state change.

## Tokens

| Role | Tokens |
|---|---|
| Text | `--ink`, `--ink-soft` (secondary), `--ink-disabled` |
| Grounds | `--page`, `--surface` (cards), `--neutral` (quiet buttons), `--group` (rows on a card), `--ground-blue` and `--ground-coral` (the cards of Settings), `--track`, `--track-off` (switch) |
| Status | `--status-downloading`, `--status-splitting`, `--status-done`, `--danger`; Ready uses `--track` |
| Keyboard focus | `--focus-ring`, 2 px off what it goes round |
| Stem lanes | `--lane-yellow`, `--lane-green` |
| Over other content | `--wave-faded`, `--drop-edge`, `--wash-faint`, `--wash-control`, `--wash-strong`, `--wash-thin`, `--wash-veil`, `--scrim` |
| Type | `--font-app`; `--text-small` 12, `--text-label` 13, `--text-name` 14, `--text-song` 15, `--text-drop` 18, `--text-title` 22, `--text-display` 36 px; `--weight-text` 600, `--weight-label` 700, `--weight-section` 750, `--weight-title` 800 |
| Sizes | `--size-control` 44, `--size-bar` 10 px; `--opacity-off` for a stem left out |
| Corners | `--radius-bar` 4, `--radius-control` 12, `--radius-group` 16, `--radius-card` 20 px, `--radius-pill` |
| Spacing | `--gap-tight` 8, `--gap-wide` 12, `--pad-card` 16 px |
| Window edges | `--pad-window` 24, `--pad-window-bottom` 20, `--pad-bar-top` 14, `--pad-bar-bottom` 10, `--gap-title` 4, `--pad-title-top` 6, `--pad-title-bottom` 14 px |
| Motion | `--motion-slide`, `--motion-sweep`; 0 ms under reduced motion |

## Parts

| Job | Part | Main props |
|---|---|---|
| Icon | `Icon` | `name` (`IconName`, list in `icon.tsx`, only icons on the screens), `size` |
| Action with text | `Button` | `tone`: black, quiet; white, danger on a coloured card; `icon`; `disabled`; `ringed` (the header's Settings, `aria-current="page"` while its screen is open) |
| Action with only an icon | `IconButton` | `icon`, `label`, `size`: small, maximise, medium; `tone`: quiet (grey, on the page: Back and the window's buttons) |
| The app's name, goes to the main screen | `Wordmark` | `onClick` |
| Box that stacks content | `Card` | `tone`: surface (white), blue and coral (coloured, 24 px padding), group (rows on a card), bar (white row of controls, popups stand above it) |
| Short text on a row of controls | `Caption` | `tone`: strong, soft |
| Card title, section name | `Heading` | `level`: page, section |
| A card's large figure | `Figure` | `text`, `hint` (on the figure's baseline) |
| The part of a card that scrolls | `ScrollArea` | `gap`: tight, wide; a box with less padding than a card sets `--scroll-reach` |
| Lists side by side, each scrolling | `Columns` | one child per column |
| A song in the queue | `SongRow` | `name`, `play`, `badge`, `progress` or `reason`, `remove` |
| Where there is nothing yet | `EmptyArea` | `title` |
| A sentence or two on a card or in a dialog | `Paragraph` | one string, wraps |
| Song status | `Badge` | `tone`: `StatusTone` |
| How far a song or a save is | `ProgressBar` | `label`, `tone`: `StatusTone` or saving; `value` 0 to 1, left out while unknown; saving is as high as the button it replaces |
| Play a song | `PlayButton` | `playing`, `label`, `disabled` |
| On / off row | `Switch` | `label`, `on`, `hint`, `onFlip` |
| Number on a track, seek bar | `Slider` | `label`, `value`, `min`, `max`, `step` (`any` for a time), `text`, `disabled`, `onChange` |
| Slider with name and value | `LabelledSlider` | `hint` or `row` (side by side), and `Slider`'s |
| Name, hint and value over any control | `Field` | `label`, `hint`, `text` |
| One of a few | `Segments` | `label`, `options`, `text` (an option's words), `value`, `unavailable` (grey), `onPick` |
| Keep a stem | `StemToggle` | `name`, `tone`: yellow, green; `on`, `onFlip` |
| Info note | `Tooltip` | `text`, `label`, `open` (for pictures) |
| A model; the main screen's model button | `ModelCard` | `name`, `sub`, `selected`, `download`, `action`, `opens`, `onPick` |
| Modal window; mount to open | `Dialog` | `title`, `tone`: white, yellow; `size`: narrow 520, wide 1040 px; `onClose`, `locked` while it cannot be left |
| Window above its button; mount to open, in the positioned box that holds the button | `Popup` | `title` (only read out), `onClose` |
| Drop or browse for songs | `DropZone` | `title`, `hint`, `over`, `roomy`, `onBrowse` |
| One line of text input | `TextField` | `label`, `error`, and `input`'s |
| A chosen file | `FileCard` | `name`, `onRemove` |
| Folder with Browse or Change | `PathField` | `text`, `onBrowse`, `action`: Browse, Change; `tone`: white |
| One line of warning, error or success | `Notice` | `tone`: warning, error, done |
| A stem in the player | `Lane` | `name`, `tone`, `buttons`, `volume`, the waveform |
| Mute, solo | `LaneButton` | `letter`: M, S; `label`, `on`, `onFlip` |
| A stem's picture | `Waveform` | `peaks` (`WAVEFORM_BARS`), `played` 0 to 1, `faded` |
| Graphics memory as blocks, with legend; fills the height left | `MemoryBlocks` | `totalGb`, `inUseGb`, `limitGb` (null for none) |
| Three parts of a whole, sized by share; fills the height left | `SizeTiles` | `tiles`: three of `name`, `text`, `size` |

Not parts: `base.css` (page ground, font, focus ring; each part imports it), `class-names.ts`, `status-tone.ts`,
`lane-tone.ts` (a stem's colour goes by its place in the model, on every screen), `memory-grid.ts` (GB to blocks),
`tile-ranks.ts` (order and shares of the size tiles).

## Do not
- No screen put together from anything but parts: the CSS beside a screen is layout only.
- No new state of a part before the gallery shows it.
- No second copy of a part's CSS, and no screen styling that overrides a part's look.
- No generic AI look: no purple gradients, no glass blur, no emoji as icons.
