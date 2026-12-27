# Timeline

The Timeline view (top bar, Views, **Timeline**) shows the vault's history as one zoomable strip: ages
as bands across the top, dated notes in lanes below. The web build shows the same strip, read-only.
The CLI's `timeline`, `when`, `between`, `alive`, `date set` and `dates migrate` read history the
same way (see [CLI.md](CLI.md)).

## What goes on it

- **Ages** are notes with the `era` trait, in the order of their `preceded_by` / `followed_by`
  links (else by start year, else by name), or the ages the calendar file lists.
- **Events** (`event` trait) with a date, or with only an `era`, which puts them somewhere in
  that age.
- **Lives**: people (`character` trait) with `born` / `died` (or `era_of_birth` / `era_of_death`),
  drawn as thin bars.
- **Anything else** with a start or end (`founded`, `era_founded`, `dissolved`, `era_dissolved`...),
  drawn as a faint bar: a faction's rise and fall, a city's founding.
- Events with no date and no age wait in the **Not placed yet** tray.

Which fields count is set in the calendar file's `[fields]` table; the defaults are below.

## Writing dates

`date:` (and `end:` for spans). Old keys keep working: `aat-event-start-date` /
`aat-event-end-date` are read as plain years, and nothing is rewritten unless you run
`lorewright dates migrate`.

| Written | Means |
|---|---|
| `11500` | that year on the one absolute count |
| `2A 450`, `450 2A` | year 450 of the age tagged `2A` (needs the calendar file) |
| `2A 450 Harvest 14` | a day, once the calendar has months |
| `2A late`, `2A early`, `2A mid` | the last, first or middle third of the age: a soft bar |
| `2A 400s`, `11500s` | a century or decade: a soft bar |
| `c. 450`, `around 450` | roughly: a soft bar a little either side |
| `[[The Second Age]]` | somewhere in that age, no year |
| `before [[X]]`, `after [[X]]` | just before or after X, and moves when X moves |
| `during [[X]]` | inside X's span |

An age with no years (not set yet, or marked `vague`) draws as a hatched band with no scale. Its
events show their order only: along `caused_by` / `caused` where the notes say so, else by name.
Nothing there ever asks for a year, and the strip refuses to drag a mark to a year inside it.

## Accounts

Where tellings disagree on when something happened, each teller's date is drawn as a faint
dashed ghost beside the mark, with the teller on hover. Write one inline:

```markdown
> [!account] [[The Empire]]
> date: 2A 470
> The siege held for a winter, not a season.
```

or as its own note with the `account` trait, `about: "[[The Siege]]"`, `told_by`, and its own
`date` / `end`.

## The calendar file

Optional: `.lorewright/calendar.toml`. Without one, ages come from the age notes and dates are plain
year numbers.

```toml
numbering = "age"          # years restart at 1 each age ("absolute": one count; the default)
present = "4A 250"         # the present day (a line on the strip); campaigns can set `present:` too.
                           # An age with no end, if it is the last, runs to here

[[age]]
note = "The First Age"
tag = "1A"                 # short form for writing dates
# start = 1, end = 10000  # else read from the age note

[[age]]
note = "The Third Age"
vague = true               # order only, never years

[[month]]
name = "Harvest"
days = 30

[[festival]]
name = "Night of Ash"
month = "Harvest"
day = 14

[fields]                   # which fields hold what (these are the defaults)
start = ["date", "start", "year", "born", "founded", "aat-event-start-date", "era_of_birth", "era_founded", "founded_era"]
end = ["end", "died", "dissolved", "fell", "aat-event-end-date", "era_of_death", "era_dissolved"]
era = ["era"]
part_of = ["part_of"]
after = ["caused_by", "after"]
before = ["caused", "before"]
place = ["location", "inside", "province", "continent", "region"]
group = ["affiliation", "controlled_by", "society", "held_within", "participants"]
age_trait = "era"
event_traits = ["event"]
people_traits = ["character"]
```

The names above are examples only. Weekdays and moons go in the same file: see
[Calendar.md](Calendar.md), which also has a whole example calendar.

## Using the strip

- **Wheel** zooms about the cursor; **Shift + wheel**, a touchpad, or dragging empty space pans.
  **Fit** shows everything.
- **Lanes**: by `timelines` tag (a note shows in each of its tags' lanes), by kind, by place, by
  group, or one lane. Click a lane's name to fold it; ▲ ▼ move it.
- **Filter** with a query (the content browser's syntax) to draw only the notes it matches. The
  content browser's **Show on timeline** hands its current narrowing to the strip, and the strip's
  **Show in browser** hands its query back.
- An event with `part_of` (a battle inside a war) hides inside its parent until the parent's bar is
  wide enough, then opens out beneath it (`↳`). A parent with hidden events shows `+N`.
- **Hover** a mark for its date, how sure it is, its age, place, other tellers and tags. **Click**
  opens the note.
- **Drag** a mark to change its date (it snaps to the zoom's unit); drag a bar's right end to change
  when it ended; drag a chip from the tray onto the strip to date it. **Ctrl Z** takes it back.
  A rough date becomes the year it is dropped on. Age-only, relative and ordered dates aren't
  draggable: change those in the note.
- **Double-click** empty space in a lane for a new event there: it gets the date (or the age, in an
  age without years), the lane's tag, place (`location`) or group (`participants`), and is filed
  beside the nearest event in time.
