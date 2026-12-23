---
components: [panel]
status: done
summary: Every dated note on one zoomable strip, ages across the top
area: "[[Time and history]]"
plugin: "[[Timeline plugin]]"
opens_with: ☰, Panels, Timeline
dock: centre
on_web: read-only
commands:
  - "[[lorewright timeline]]"
  - "[[lorewright when]]"
  - "[[lorewright between]]"
  - "[[lorewright alive]]"
  - "[[lorewright date]]"
covers:
  - crates/plugins/timeline/src/**
  - crates/calendar-model/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Timeline

## What it shows

Ages as bands across the top; dated notes in lanes below: events as marks or bars, lives as thin
bars, anything else with a start or end (a faction's rise and fall) as a faint bar. Undated events
wait in the **Not placed yet** tray.

## Using it

- **Move**: the wheel zooms about the pointer; Shift + wheel, a touchpad or dragging empty space
  pans; **Fit** shows everything.
- **Lanes**: by `timelines` tag, by kind, by place, by group, or one lane. Click a lane's name to
  fold it; ▲ ▼ move it.
- **Filter** with a query: only matching notes are drawn. The [[Content Browser]]'s **Show on
  timeline** hands its narrowing over; **Show in browser** hands it back.
- **Nesting**: an event `part_of` another hides inside it until the parent's bar is wide enough,
  then opens out beneath it. A parent with hidden events shows `+N`.
- **Hover** a mark for its date, how sure it is, its age, place, other tellers and tags; **click**
  opens the note.
- **Change dates by dragging**: drag a mark (it snaps to the zoom's unit), drag a bar's right end
  to change when it ended, drag a chip from the tray onto the strip to date it. **Ctrl Z** takes it
  back. Rough, age-only and relative dates aren't draggable: change those in the note.
- **Double-click** empty space in a lane for a new event there, dated, tagged, placed and filed
  beside the nearest event.

The website shows the same strip, read-only.
