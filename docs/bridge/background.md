# The background

A picture behind the window, or behind Home alone: one of the listener's own,
or the cover of the song that plays. As in [the rest of the bridge](../bridge.md)
the app owns the truth, and an action's result shows in the same frame.

The background belongs to this computer, not to the account: it stays when the
listener signs out.

## Shared state

| Key | Value |
| --- | --- |
| `background` | how the background looks, see below. `nil` in an app without it: draw no background and no settings for it |

```luau
{
	kind: string,         -- "none", "image", "playing"
	where: string,        -- "window" (behind everything) or "home" (Home's page alone)
	effect: string,       -- "none", "dither", "ascii", "halftone", "scanlines"
	dim: number,          -- 0 to 1: how far past what reading needs it is dimmed
	blur: number,         -- 0 to 1
	-- Where the picture lies in what it fills, always covering it.
	x: number, y: number, -- 0 to 1: which part shows, 0.5 is the middle
	zoom: number,         -- 1 (it just covers) to 4
	-- The listener's picture, kept while `kind` is another one.
	picture: {
		id: string,       -- another one for each picture kept
		src: string?,     -- the app's own copy. nil with a `problem`
		width: number, height: number, -- in pixels
		light: number, dark: number,   -- see below
		problem: string?, -- why it does not show, in words
	}?,
	-- The playing song's cover, while `kind` is "playing". When the song
	-- changes the last one stays until the next was looked at. nil while
	-- nothing plays or the song has none.
	cover: { src: string, light: number, dark: number }?,
	keeping: boolean,     -- a chosen picture is being read and copied
	error: string?,       -- why the last chosen one was not kept, in words. The one before it stays
}
```

`light` and `dark` are how light the picture's lightest and darkest parts are,
as greys from 0 (black) to 1 (white). The interface works out from them how
much of the theme's own background has to lie over the picture for text to be
readable; `dim` only adds to that.

## Actions

| Action | Argument | |
| --- | --- | --- |
| `background_set` | `{ kind?, where?, effect?, dim?, blur? }` | changes what is named. An unknown word changes nothing |
| `background_place` | `{ x, y, zoom }` | |
| `background_keep` | `{ path }` | reads the file, keeps a copy and shows it: `kind` turns to "image", unless another was chosen meanwhile. `keeping` is true until then. A later one wins over an earlier one |
| `background_remove` | | deletes the copy, never the original. `kind` turns to "none" |
| `background_failed` | `{ id }` | the interface could not draw `picture` with this id: the app looks at its copy and fills `problem` |

## What the app keeps

A chosen picture may be a PNG, JPEG, GIF (its first frame), WebP, BMP or TIFF
of at most 64 MB and 100 million pixels. The app reads it off the interface's
thread, turns it upright, shrinks it to 3,840 pixels on its longest side, and
writes it anew as a JPEG, or as a PNG where it is see-through. So the original
may move or go, and what a camera wrote into it (a place, a name) is not
copied. The copy is in `background/` in Spotium's data folder, and the rest of
the choices in `background.json` beside the settings. Values that file has and
this version does not know are read as the default.

## Using the layer elsewhere

`ui/ds/background.luau` knows nothing of the window: `Layer { look = function()
return { src, light, dark, … } end }` fills the box it is put in, fades from
one picture to the next, and lays as much of the theme's `ground` over it as
text needs. With `panels = "app.panel"` it counts on all text standing on such
a panel. `ui/screens/backdrop.luau` is the window's own: what lies over it
takes `backdrop.page` as its ground, or `backdrop.bars` as a glass bar's tint,
and both are the theme's own while there is no picture.

While a picture is shown `ui/ds/lift.luau` brings the theme's quiet text and
its accent nearer to its main text. Small text then keeps 4.5:1 over any
picture without the ground having to hide it. The pages in a cover's own
colour (the lyrics, the full screen player and the mini player) stay solid.
