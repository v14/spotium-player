# The bridge: settings, sound and the Mac

This adds to [`../bridge.md`](../bridge.md), and its rules hold here too: the
app owns the shared keys, everything is optimistic, and a missing value is
`nil`.

## Shared state

| Key | Value |
| --- | --- |
| `settings` | every setting, see below. There from the start |
| `sleep` | the sleep timer, `nil` while it is off: `{ mode, left_ms, counting, stamp }`. `mode`: `time` or `end` (of this song or episode). `left_ms` is what was left when `stamp` changed; the interface counts it down by itself, unless `counting` is false: the song it waits for is paused. `nil` for `end` while the length is not known |
| `visualiser` | `{ bars: {number}, peaks: {number} }`, 24 bars from 0 to 1, low notes first. Written up to 30 times a second, and only between `visualiser_shown { on = true }` and `{ on = false }`; `nil` otherwise. Holds still in silence |
| `beat` | `{number}`, the three small bars beside what plays: low, middle and high notes, each from 0 to 1 in steps of 1/24. Each moves in the range its part of the sound had lately, after the equalizer and before the volume. Written with `visualiser`, or up to 20 times a second without it, and only between `beat_shown { on = true }` and `{ on = false }`; `nil` otherwise |
| `mini` | boolean: whether the mini player should be open |
| `upcoming` | an album that is not out yet, shown as a sheet over the page. `nil` when none is open. See "Albums to come" |
| `spotify_app` | playing through the Spotify app on this Mac: `{ installed, on, status }`. `status`: `off`, `starting` (show a spinner), `on` |

`position` gains `rate: number`: how many milliseconds of the song pass in a
millisecond. 1 for songs, the podcast speed for episodes. The bar moves at it.

`player` gains `episode: boolean`: draw the speed button and the two 15 second
buttons where shuffle and repeat are.

`settings`:

```luau
{
	-- Sound
	quality: string,      -- "low" (96 kbps), "normal" (160), "high" (320)
	normalise: boolean,   -- the same loudness for every song
	crossfade: number,    -- seconds, 0 to 12. 0 is off. Albums played in order stay gapless
	mix: boolean,         -- line the overlap up with the beat. Only while crossfade is over 0
	mono: boolean,
	balance: number,      -- -1 left to 1 right
	sing_along: boolean,  -- lowers the voice. Approximate: say so. Off again at every start
	speed: number,        -- of podcasts, 0.5 to 3.5
	equalizer: {
		on: boolean,
		preamp: number,   -- dB
		bands: { { hz: number, db: number } }, -- ten, -12 to 12 dB
		preset: string?,  -- the preset these bands are, if they are one
		presets: { string }, -- their names, in order, the listener's own first
		own: { string },  -- those of them the listener saved, which can be deleted
	},
	output: string,       -- the id of the device in use, "" follows the Mac
	outputs: { { id: string, name: string } }?, -- read by `settings_shown`

	-- Playing
	autoplay: boolean,    -- similar songs after the last one
	fewer_repeats: boolean, -- shuffle puts songs heard lately last

	-- Storage
	cache: boolean,       -- keep songs that were played, so they need no download
	cache_limit_mb: number, -- 512, 1024, 2048, 4096, 8192 or 16384
	cache_used: number?,  -- bytes, read by `settings_shown`
	cache_clearing: boolean,
	local_files: string?, -- the folder of Local Files, see local.md

	-- The Mac
	start_with_mac: boolean,
	menu_bar: boolean,    -- an item in the menu bar, with the song and its controls
	notify: boolean,      -- a notification when the song changes and Spotium is not in front
	spotify_links: boolean, -- Spotium opens `spotify:` links. The Mac asks the listener itself
	shortcuts: { { id: string, label: string, keys: string?, problem: string? } },

	-- Network
	proxy: {
		mode: string,     -- "off", "system", "http", "socks"
		host: string, port: string, username: string,
		has_password: boolean, -- the password itself never comes back
		applying: boolean,
		problem: string?, -- why the last one was not taken
	},
}
```

`shortcuts` are the global ones, which work while another app is in front:
`toggle`, `next`, `previous`, `volume_up`, `volume_down`, `like`, `show`.
`keys` is `nil` until the listener sets one, as `"cmd+alt+right"`: any of
`cmd`, `alt`, `ctrl`, `shift`, then one key (`a` to `z`, `0` to `9`, `f1` to
`f20`, `space`, `left`, `right`, `up`, `down`, `return`, `tab`, `escape`,
`delete`, `-`, `=`, `[`, `]`, `;`, `'`, `,`, `.`, `/`, `\`, `` ` ``). `problem`
says why it does not work, such as another app holding it.

A change of `quality`, `normalise`, `output`, `cache`,
`cache_limit_mb` or the local files folder starts the player again: the song goes on from where it was, after a moment
of silence.

`autoplay` counts from the next pause or the next song that is chosen, so
that switching it does not interrupt the music.

`fewer_repeats` is off at first. With it on, a shuffled playlist or album is
played in an order of our own, so other devices show the songs without the
playlist's name.

## Actions

| Action | Argument | |
| --- | --- | --- |
| `settings_shown` | `{ on }` | while on, reads `outputs` and `cache_used` |
| `set` | `{ name, value }` | one of the plain values of `settings`: `quality`, `normalise`, `crossfade`, `mix`, `mono`, `balance`, `sing_along`, `speed`, `output`, `autoplay`, `fewer_repeats`, `cache`, `cache_limit_mb`, `start_with_mac`, `menu_bar`, `notify`, `spotify_links`. Sliders may send it while dragging |
| `equalizer` | `{ on?, preamp?, band?, db?, preset? }` | `band` counts from 1 and goes with `db`. `preset` is a name |
| `equalizer_save` | `{ name }` | keeps the bands and the preamp as a preset of the listener's own. A name of theirs is replaced, a built-in one is refused with a notice |
| `equalizer_delete` | `{ name }` | one of `own` |
| `local_files` | `{ on }` | `true` asks for a folder with the Mac's own dialog, `false` forgets it |
| `cache_clear` | | the songs only. Nothing in the library changes |
| `proxy` | `{ mode, host?, port?, username?, password? }` | on Save, not while typing. No `password` keeps the saved one, but only for the same host. `""` forgets it |
| `shortcut` | `{ id, keys? }` | no `keys` clears it |
| `sleep` | `{ minutes? }` or `{ end_of_song = true }` | neither turns the timer off. Sound fades over the last seconds |
| `skip` | `{ seconds }` | from here, `-15` or `15` |
| `visualiser_shown` | `{ on }` | |
| `beat_shown` | `{ on }` | small bars that move with the sound come into view, or the last of them leaves it. Not for another device's sound, which cannot be read here |
| `mini_player` | `{ on? }` | without `on`, the other way round |
| `spotify_app` | `{ on }` | plays through the Spotify app on this Mac, or here again |
| `pre_save` | `{ uri, on }` | the album in `upcoming` |
| `upcoming_close` | | the sheet is gone |
| `open_link` | `{ url }` | a `spotify:` or `https://open.spotify.com/` link, or one of our own: opens its page, plays a song |

## Playing through the Spotify app

With `spotify_app { on = true }` the app starts Spotify in the background if
it does not run, waits for it among the listener's devices and moves the music
there. Every control goes on working. It is how to hear lossless sound and
audiobooks: Spotify's own player does the playing. `settings` that shape the
sound (equalizer, crossfade, speed, Sing Along, the visualiser) have no effect
meanwhile, so grey them out while `spotify_app.status` is `on` or
`player.device` is set.

## Albums to come

A link to an album that is not out yet (`spotify:prerelease:…`, from `open`,
`open_link` or a pasted address) opens no page. It sets `upcoming`:

```luau
{
	uri: string,          -- what `pre_save` takes
	loading: boolean,     -- only `uri` is known yet
	problem: string?,     -- it could not be read, in words
	name: string?, artists: string?, artist_uri: string?,
	image: string?,
	release: number?,     -- seconds since 1970
	songs: { { name: string?, artists: string? } }, -- a song without a name is not known yet
	saved: boolean?,      -- `nil` while Spotify has not said: draw no button
}
```

When it comes out while it is open, or was out already, its album page opens
instead.

## Links and Apple Shortcuts

Spotium has a link scheme of its own. The "Open URLs" action of Apple's
Shortcuts app sends these, and so does `open` in a terminal:

| Link | |
| --- | --- |
| `spotium://play?uri=spotify:album:…` | plays it. An `open.spotify.com` link works too |
| `spotium://open?uri=…` | opens its page |
| `spotium://play`, `pause`, `toggle`, `next`, `previous` | |
| `spotium://skip?seconds=-15` | |
| `spotium://volume?percent=40` | |
| `spotium://sleep?minutes=30`, `sleep?end=1`, `sleep` | the last one turns it off |

The ones that open something bring Spotium to the front. The others, such as
`next`, leave the listener where they are.

## Windows

The interface draws them. The mini player is a `ui.window` that is open while
`mini` is true, stays on top, and sends `mini_player { on = false }` when it is
closed. Full screen is `ui.window.full_screen`, with nothing from the app.

Closing the main window hides it and the music goes on. The Dock icon, the
menu bar item, a link and the `show` shortcut bring it back, as it was. Cmd+Q
and Quit end Spotium. The interface has nothing to do for this.

The Dock icon's menu has play or pause, next and previous. While music plays
on this Mac it does not go to sleep by itself; its display still does.
