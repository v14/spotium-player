# The bridge: themes and how the interface looks

This adds to [`../bridge.md`](../bridge.md), and its rules hold here too: the
app owns the shared keys, everything is optimistic, and a missing value is
`nil`.

The app keeps the choices and reads the listener's own theme files. Which
themes are built in, and every colour that follows from a theme, is the
interface's: `ui/ds/palettes.luau` and `ui/ds/derive.luau`.

## Shared state

| Key | Value |
| --- | --- |
| `look` | the choices, see below. There before the interface runs, so the first frame wears the chosen theme |
| `themes` | the listener's own themes, see below. Read before the interface runs if one of them is worn |
| `fonts` | the font families on this Mac, in order: `{string}`. `nil` until `fonts_wanted` |
| `version` | Spotium's own, `"0.1.0"`, for About |

`look`:

```luau
{
	follow: string,       -- "system", "light", "dark"
	light: string,        -- the id of the theme worn while it is light
	dark: string,         -- and while it is dark. "spotium" from the start
	accent: string,       -- "theme" for the theme's own, or a preset of the interface's
	accent_everywhere: boolean, -- the play button, hearts, chips and bars wear the accent too; links and playing marks always do
	glass: boolean,       -- off: the window and everything on it is solid
	reduce_motion: boolean,
	tint: boolean,        -- colour from the album cover
	size: number,         -- of the whole interface, 0.8 to 1.5
	compact: boolean,     -- compact song rows
	font: string,         -- a family, "" for the interface's own
	text_size: number,    -- of body text in points, 11 to 18. 13 from the start
	lyrics_font: string,  -- a family, "" for the interface font
	lyrics_size: number,  -- points, 20 to 48. 32 from the start
	lyrics_width: number, -- points, 480 to 1200, 0 for all there is
}
```

An id the interface does not know (a file that is gone) is drawn as
`spotium`. A font that is not installed any more stays chosen, and the
interface's own draws.

`themes`:

```luau
{
	own: { { id: string, file: string, name: string, from: string?, dark: Palette?, light: Palette? } },
	broken: { { file: string, problem: string } }, -- in plain words
	-- What the last import came to, until `theme_import_seen`
	import: { busy: boolean, added: { { id: string, name: string } }, failed: { { file: string, problem: string } } }?,
	saved: { id: string, stamp: number }?, -- the last theme `theme_save` wrote
}
```

`id` is `own:` and the file's name without `.json`, so a theme that is renamed
keeps it. `from` says where an imported one came from. A file that breaks
while it is being edited stays in `own` as it last was, and is in `broken` too.

`Palette`, each colour as `"#rrggbb"`: `background`, `text` and `accent` are
always there, `raised`, `muted`, `faint`, `danger`, `shell` (the window behind
the panels) and `card` (the panels) may be missing and are worked out.

## Theme files

One file is one theme, in the `themes` folder beside `settings.json`:

```json
{
	"name": "Pine",
	"dark": { "background": "#101914", "text": "#e6efe9", "accent": "#5fd39a" },
	"light": { "background": "#ffffff", "text": "#18211c", "accent": "#0a7a4b" }
}
```

At least one of `dark` and `light`. Comments and trailing commas are fine. Up
to 64 KB a file and 200 files.

## Actions

| Action | Argument | |
| --- | --- | --- |
| `look` | any of the fields of `look` | the others stay as they are. Values out of range are brought into it. Sliders may send it while dragging |
| `themes_shown` | `{ on }` | while on (Settings is open) or while an own theme is worn, changes to the folder show within a second |
| `themes_folder` | | opens the folder in Finder, made if it is not there |
| `theme_save` | `{ id?, name, dark?, light?, wear?, reveal? }` | `id` replaces that own theme, without it a new file is made. `wear`: `"both"`, `"light"` or `"dark"`. `reveal` shows the file in Finder |
| `theme_rename` | `{ id, name }` | |
| `theme_remove` | `{ id }` | deletes the file. Wherever it was worn, `spotium` is again |
| `theme_import` | `{ paths }` | VS Code colour themes, or Spotium's own files: chosen in the Mac's own dialog or dropped on the page. A folder, or the `package.json` in it, is an extension's: every theme it lists |
| `theme_import_seen` | | `import` is gone |
| `fonts_wanted` | | reads `fonts`, once a run |

## For the interface's other screens

`ui/ds/look.luau` answers what is not a colour, each tracked:

| | |
| --- | --- |
| `look.tint()` | whether to colour anything from a cover |
| `look.compact()` | whether song rows are compact |
| `look.bars()` | the tint of the top bar and the player bar, or `nil` |
| `look.lyrics_width()` | points, or `nil` for all there is |
| `look.lyrics_scale()` | the lyrics' size against 32 points, for what stands beside the words |

`ui/ds/motion.luau`'s `reduced()` and `reduced_now()` answer for the Mac's own
"Reduce motion" and for the switch.

Tokens beside the ones in `ui/ds/theme.luau`:

| Token | |
| --- | --- |
| `$app.fill` | the filled part of a bar one drags, or of one that shows how far something is |
| `$app.bars` | the tint of the bars of glass at the window's top and foot. Write `tint = look.bars`: Spotium's own theme leaves that glass as the Mac makes it |
| `$lyrics.font`, `$lyrics.size`, `$lyrics.line` | the sung lyrics |
| `$lyrics.small`, `$lyrics.small.line` | the same in a narrow window |
| `$lyrics.plain`, `$lyrics.plain.line` | lyrics without times |
| `$lyrics.under`, `$lyrics.under.line` | a translation under its line |
| `$lyrics.full`, `$lyrics.pane` | the lines on the full screen player and beside the page, each with `.line`, `.under` and `.under.line`; `$lyrics.pane.plain` and `.line` for lyrics without times there |
| `$type.13`, `$line.20` and so on | a text size and a line height that follow `text_size`. Write these where a number would go; `scripts/type-tokens.sh` turns the numbers in `ui/` into them |

A picture behind the window (another area's) lies over `$background` and under
the panels. `$app.wash`, `$app.panel` and the rest keep their text readable
over it.
