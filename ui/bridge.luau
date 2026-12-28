-- The interface's side of docs/bridge.md: the shared state the app writes
-- and this interface only reads, and the actions it sends.

export type Session = {
	status: "starting" | "signed_out" | "signing_in" | "connecting" | "ready" | "failed",
	name: string?,
	image: string?,
	message: string?,
	client_id: string?,
	problem: ("client_id" | "account" | "expired")?,
}

export type Playlist = {
	id: string,
	uri: string,
	name: string,
	image: string?,
	owner: string?,
	mine: boolean?,
	can_edit: boolean?,
	depth: number,
	folder: boolean,
	-- Milliseconds since 1970: when it was played and added last.
	played: number?,
	added: number?,
}

export type SortBy = "custom" | "title" | "artist" | "album" | "added" | "duration" | "date"

export type Page = {
	uri: string,
	kind: "playlist" | "liked" | "local" | "album" | "artist" | "show",
	kind_label: string?,
	title: string,
	description: string?,
	owner: string?,
	owner_image: string?,
	image: string?,
	header_image: string?,
	color: string?,
	total: number,
	duration_ms: number?,
	loading: boolean,
	error: string?,
	saved: boolean?,
	filter: string,
	sort: SortBy,
	descending: boolean,
	can_edit: boolean?,
	mine: boolean?,
	year: string?,
	-- Whether its songs can be hidden.
	can_hide: boolean?,
	-- A podcast's: only the episodes not heard out show.
	unplayed: boolean?,
	-- Spotify's DJ, which has no list of songs.
	is_dj: boolean?,
	-- A playlist's: whether others find it, once that is known.
	public: boolean?,
	-- An album's.
	artist_uri: string?,
}

-- One artist of a song by several.
export type By = { name: string, uri: string? }

export type Row = {
	id: string,
	position: number,
	loaded: boolean,
	uri: string?,
	name: string?,
	artists: string?,
	artist_uri: string?,
	-- Each artist, when there are several.
	by: { By }?,
	album: string?,
	album_uri: string?,
	image: string?,
	duration_ms: number?,
	added: string?,
	explicit: boolean?,
	playable: boolean?,
	liked: boolean?,
	plays: number?,
	disc: number?,
	added_by: { name: string, image: string? }?,
	hidden: boolean?,
	-- Of an episode: where the listener stopped, and whether it was heard out.
	progress_ms: number?,
	finished: boolean?,
	-- On Local Files: the file is on this Mac, and it is in the account.
	mac: boolean?,
	account: boolean?,
}

export type Chip = { id: string, label: string, icon: string? }

export type Chips = {
	kind: "tuning" | "filter",
	items: { Chip },
	selected: string?,
	pending: string?,
}

export type Shuffling = "off" | "on" | "smart"

export type Player = {
	uri: string,
	row: string?,
	context: string?,
	name: string,
	artists: string,
	artist_uri: string?,
	by: { By }?,
	album: string?,
	-- Where the album is, once the app says it.
	album_uri: string?,
	image: string?,
	large_image: string?,
	color: string?,
	duration_ms: number,
	playing: boolean,
	waiting: boolean,
	shuffling: Shuffling,
	-- Whether a press on shuffle can lead to Smart Shuffle.
	smart: boolean,
	["repeat"]: "off" | "all" | "one",
	liked: boolean,
	volume: number,
	device: string?,
	-- DJ plays, and what its voice says: "" while the words are not known.
	is_dj: boolean?,
	dj: string?,
	-- DJ was asked for a song that is not there yet: the one here is the old one.
	dj_asked: boolean?,
	episode: boolean?,
	explicit: boolean?,
}

-- `rate`: how many milliseconds of the song pass in one.
export type Position = { ms: number, stamp: number, running: boolean, rate: number? }

export type Queued = {
	id: string,
	uri: string,
	name: string,
	artists: string,
	image: string?,
	duration_ms: number,
	queued: boolean,
	artist_uri: string?,
	by: { By }?,
	album_uri: string?,
	liked: boolean?,
	explicit: boolean?,
}

-- An item on a shelf or in the library.
export type Card = {
	id: string,
	uri: string,
	kind: "playlist" | "album" | "artist" | "show" | "episode" | "song" | "liked" | "local" | "genre" | "person" | "concert" | "venue" | "link" | "credit" | "chapter",
	title: string,
	subtitle: string?,
	image: string?,
	round: boolean,
	saved: boolean?,
	added: number?,
	played: number?,
	-- What only some kinds have (docs/bridge/pages.md).
	color: string?,
	url: string?,
	at: number?,
	detail: string?,
	progress_ms: number?,
	duration_ms: number?,
	finished: boolean?,
	seek_to: number?,
	fresh: boolean?,
}

-- `more` is the address of all of it.
export type Shelf = { id: string, title: string, items: { Card }, more: string? }

-- What the library holds beside the playlists: each list is nil until read,
-- and named in `failed` when it could not be.
export type Library = {
	playlists: { Card }?,
	albums: { Card }?,
	artists: { Card }?,
	shows: { Card }?,
	failed: { [string]: boolean }?,
}

-- Where one is, and whether there is somewhere to go back or forward to.
export type Nav = { back: boolean, forward: boolean, uri: string }

export type Home = {
	greeting: string,
	recent: { Card },
	shelves: { Shelf },
	loading: boolean,
	error: string?,
	filters: { { id: string, label: string } }?,
	filter: string?,
}

export type Search = {
	text: string,
	loading: boolean,
	error: string?,
	top: Card?,
	songs: { Row },
	artists: { Card },
	albums: { Card },
	playlists: { Card },
	shows: { Card },
	episodes: { Card },
	-- Which kinds have more, and the one whose next answers are on their way.
	rest: { [string]: boolean }?,
	more: string?,
}

-- What an artist's page has beside its popular songs, which are `rows`.
export type Artist = {
	uri: string,
	following: boolean?,
	listeners: number?,
	releases: { Shelf },
	related: { Card },
}

export type Line = { ms: number?, text: string, translation: string? }
export type Lyrics = {
	uri: string,
	-- "failed": they could not be looked for. `lyrics_retry` asks again.
	status: "loading" | "ready" | "none" | "failed",
	synced: boolean,
	lines: { Line },
	languages: { { id: string, label: string } }?,
	language: string?,
}

export type Device = {
	id: string,
	name: string,
	kind: "computer" | "phone" | "speaker" | "tv" | "cast" | "other",
	active: boolean,
	here: boolean,
	volume: number?,
}

export type Friend = {
	id: string,
	name: string,
	image: string?,
	song: string,
	artists: string,
	uri: string,
	playing: boolean?,
	context: string?,
	context_name: string?,
	-- Milliseconds since 1970.
	at: number,
}

-- The account: docs/bridge/account.md. Nil means it is not known, or not for
-- this account, and then nothing is drawn for it.
export type Account = {
	pins: { string }?,
	hidden_artists: { string }?,
	left_out: { string }?,
	finished: { string }?,
	folders: boolean?,
	jam: boolean?,
	prompted: boolean?,
}

export type Suggested = { uri: string, loading: boolean, songs: { Row } }
export type PageShuffle = { uri: string, mode: Shuffling, smart: boolean }
-- The shuffle buttons of the open page and the open place.
export type Shuffles = { page: PageShuffle?, place: PageShuffle? }
export type Sharing = { uri: string, pending: boolean, link: string? }

export type Guest = { id: string, name: string, image: string?, me: boolean, host: boolean }
export type Qr = { size: number, runs: { { x: number, y: number, w: number } } }
export type Jam = {
	host: boolean,
	pending: boolean,
	people: { Guest },
	link: string?,
	qr: Qr?,
	device: string?,
	here: boolean,
	queue_only: boolean?,
	guest_volume: boolean?,
	can_remove: boolean,
}

export type Blend = {
	pending: boolean,
	link: string?,
	invitation: {
		title: string,
		subtitle: string?,
		button: string?,
		people: { { name: string, image: string? } },
		can_join: boolean,
		uri: string?,
	}?,
}

export type Rating = { uri: string, average: number?, total: number, mine: number?, can_rate: boolean, pending: boolean }

export type Comment = {
	id: string,
	text: string,
	name: string,
	image: string?,
	-- Milliseconds since 1970.
	at: number?,
	mine: boolean,
	-- It is on its way to Spotify.
	pending: boolean?,
	pinned: boolean,
	waiting: boolean,
	sensitive: boolean,
	likes: number,
	replies: number?,
	answers: { Comment }?,
}
export type Comments = {
	uri: string,
	loading: boolean,
	total: number,
	items: { Comment },
	more: boolean,
	can_comment: boolean,
	can_reply: boolean,
	sending: boolean,
}

export type Prompted = {
	ideas: { { id: string, text: string } },
	making: boolean,
	error: string?,
	open: { uri: string, prompt: string, summary: string?, pending: boolean }?,
}
-- A question before adding songs that a playlist already has.
export type Duplicate = { uri: string, name: string, have: number, total: number, songs: { string } }
-- A playlist's new cover, before it is sent.
export type NewCover = { uri: string, status: "choosing" | "ready" | "sending", image: string?, error: string? }

-- The players (docs/bridge/sound.md and pages.md) --------------------------

-- `left_ms` is what was left as it arrived.
export type Sleep = { mode: "time" | "end", left_ms: number?, counting: boolean?, stamp: number }
export type Visualiser = { bars: { number }, peaks: { number } }
export type SpotifyApp = { installed: boolean, on: boolean, status: "off" | "starting" | "on" }
export type Said = { ms: number?, text: string, heading: boolean? }
export type Transcript = {
	uri: string,
	status: "loading" | "ready" | "none",
	language: string?,
	lines: { Said },
}
-- What Now Playing says about the song. Read between `now_shown` on and off.
export type Credited = { name: string, roles: string?, uri: string? }
export type About = {
	uri: string,
	loading: boolean,
	artist: { uri: string, name: string?, image: string?, text: string?, listeners: string? }?,
	credits: { { title: string?, people: { Credited } } },
	source: string?,
}
export type Chapter = { ms: number, title: string, image: string? }
export type Chapters = { uri: string, items: { Chapter } }

export type Notice = { id: string, text: string, tone: "info" | "error" }

-- Places, what stands at a page's end, and the tools (docs/bridge/pages.md).
export type Choice = { id: string, label: string?, options: { { id: string, label: string } }, selected: string }
export type Section = {
	id: string,
	title: string?,
	style: "shelf" | "grid" | "tiles" | "list" | "songs",
	items: { Card },
	rows: { Row }?,
	more: string?,
	rest: boolean?,
	loading: boolean?,
}
export type Link = { title: string, subtitle: string?, url: string }
export type Place = {
	uri: string,
	kind: string,
	title: string,
	subtitle: string?,
	image: string?,
	round: boolean?,
	color: string?,
	text: string?,
	facts: { { label: string, value: string } }?,
	links: { Link }?,
	pictures: { string }?,
	choices: { Choice }?,
	sections: { Section }?,
	loading: boolean,
	error: string?,
	empty: string?,
	playable: boolean?,
	saveable: boolean?,
}
export type More = { uri: string, sections: { Section }, loading: boolean }
export type Towns = { text: string, loading: boolean, selected: string?, items: { { id: string, name: string } } }
export type Check = { uri: string, loading: boolean, read: number, total: number, twice: { Row }, missing: { Row } }

-- An album that is not out yet. `release` is in seconds since 1970, and
-- `saved` is nil while Spotify has not said.
export type Upcoming = {
	uri: string,
	loading: boolean,
	problem: string?,
	name: string?,
	artists: string?,
	artist_uri: string?,
	image: string?,
	release: number?,
	songs: { { name: string?, artists: string? } },
	saved: boolean?,
}

-- docs/bridge/background.md
export type Background = {
	kind: string,
	where: string,
	effect: string,
	dim: number,
	blur: number,
	x: number,
	y: number,
	zoom: number,
	picture: {
		id: string,
		src: string?,
		width: number,
		height: number,
		light: number,
		dark: number,
		problem: string?,
	}?,
	cover: { src: string, light: number, dark: number }?,
	keeping: boolean,
	error: string?,
}

-- docs/bridge/local.md
export type Importing = {
	id: string,
	title: string,
	status: "waiting" | "sending" | "processing" | "failed",
	share: number,
	error: string?,
	again: boolean?,
}
export type Picked = { id: string, title: string, artists: string?, image: string?, duration_ms: number }
export type Picking = { reading: boolean, files: { Picked }, left_out: string?, left_ms: number }
export type LocalPerson = { id: string, name: string, image: string?, pending: boolean }
export type LocalPeople = {
	uri: string,
	name: string,
	loading: boolean,
	error: string?,
	most: number?,
	items: { LocalPerson },
}
export type Local = {
	folder: string?,
	reading: boolean,
	here: boolean,
	files: number,
	imported: number,
	skipped: number,
	only: "all" | "account" | "mac",
	hours: { used: number, total: number }?,
	refused: string?,
	importing: { Importing },
	picked: Picking?,
	people: LocalPeople?,
}

local M = {}

M.LIKED = "spotify:collection"
M.LOCAL = "spotify:local-files"
-- The two places that are not pages.
M.HOME, M.SEARCH = "spotify:home", "spotify:search"

M.session = ui.shared("session", { status = "starting" } :: Session)
M.playlists = ui.shared("playlists", {} :: { Playlist })
M.page = ui.shared("page", nil :: Page?)
M.rows = ui.shared("rows", {} :: { Row })
M.chips = ui.shared("chips", nil :: Chips?)
M.player = ui.shared("player", nil :: Player?)
M.position = ui.shared("position", { ms = 0, stamp = 0, running = false } :: Position)
M.queue = ui.shared("queue", {} :: { Queued })
M.library = ui.shared("library", nil :: Library?)
M.nav = ui.shared("nav", nil :: Nav?)
M.home = ui.shared("home", nil :: Home?)
M.search = ui.shared("search", nil :: Search?)
M.artist = ui.shared("artist", nil :: Artist?)
M.lyrics = ui.shared("lyrics", nil :: Lyrics?)
M.devices = ui.shared("devices", nil :: { Device }?)
M.friends = ui.shared("friends", nil :: { Friend }?)
M.notice = ui.shared("notice", nil :: Notice?)
M.account = ui.shared("account", nil :: Account?)
M.suggested = ui.shared("suggested", nil :: Suggested?)
M.shuffling = ui.shared("shuffling", nil :: Shuffles?)
-- The songs that were heard last, the newest first.
M.heard = ui.shared("heard", nil :: { Queued }?)
-- The songs Smart Shuffle put into what plays.
M.mixed = ui.shared("mixed", nil :: { string }?)
M.sharing = ui.shared("sharing", nil :: Sharing?)
M.jam = ui.shared("jam", nil :: Jam?)
M.blend = ui.shared("blend", nil :: Blend?)
M.rating = ui.shared("rating", nil :: Rating?)
M.comments = ui.shared("comments", nil :: Comments?)
M.prompted = ui.shared("prompted", nil :: Prompted?)
M.duplicate = ui.shared("duplicate", nil :: Duplicate?)
-- How many of the songs being added each playlist has, by its address.
M.holding = ui.shared("holding", nil :: { [string]: number }?)
M.cover = ui.shared("cover", nil :: NewCover?)
-- Whether this Mac has a network.
M.online = ui.shared("online", true)
M.background = ui.shared("background", nil :: Background?)
M.local_files = ui.shared("local", nil :: Local?)

M.place = ui.shared("place", nil :: Place?)
M.more = ui.shared("more", nil :: More?)
M.towns = ui.shared("towns", nil :: Towns?)
M.searches = ui.shared("searches", nil :: { Card }?)
-- The words on an episode's page, and those of the episode that plays.
M.transcript = ui.shared("transcript", nil :: Transcript?)
M.spoken = ui.shared("spoken", nil :: Transcript?)
M.about = ui.shared("about", nil :: About?)
M.check = ui.shared("check", nil :: Check?)
M.sleep = ui.shared("sleep", nil :: Sleep?)
-- How high the three small bars beside what plays stand: low notes, middle
-- and high, each from 0 to 1.
M.beat = ui.shared("beat", nil :: { number }?)
M.visualiser = ui.shared("visualiser", nil :: Visualiser?)
M.mini = ui.shared("mini", false)
M.spotify_app = ui.shared("spotify_app", nil :: SpotifyApp?)
M.chapters = ui.shared("chapters", nil :: Chapters?)
M.upcoming = ui.shared("upcoming", nil :: Upcoming?)

-- Settings and themes (docs/bridge/themes.md, docs/bridge/sound.md) ------------

export type Palette = {
	background: string,
	raised: string?,
	text: string,
	muted: string?,
	faint: string?,
	accent: string,
	danger: string?,
	shell: string?,
	card: string?,
}

-- How the interface looks, as the listener chose it.
export type Look = {
	follow: string,
	light: string,
	dark: string,
	accent: string,
	accent_everywhere: boolean,
	glass: boolean,
	reduce_motion: boolean,
	tint: boolean,
	size: number,
	compact: boolean,
	font: string,
	text_size: number,
	lyrics_font: string,
	lyrics_size: number,
	lyrics_width: number,
}

export type OwnTheme = { id: string, file: string, name: string, from: string?, dark: Palette?, light: Palette? }
export type Broken = { file: string, problem: string }

export type Themes = {
	own: { OwnTheme },
	broken: { Broken },
	import: { busy: boolean, added: { { id: string, name: string } }, failed: { Broken } }?,
	saved: { id: string, stamp: number }?,
}

export type Equalizer = {
	on: boolean,
	preamp: number,
	bands: { { hz: number, db: number } },
	preset: string?,
	presets: { string },
	own: { string },
}

export type Shortcut = { id: string, label: string, keys: string?, problem: string? }

export type Proxy = {
	mode: string,
	host: string,
	port: string,
	username: string,
	has_password: boolean,
	applying: boolean,
	problem: string?,
}

export type Settings = {
	quality: string,
	normalise: boolean,
	crossfade: number,
	mix: boolean,
	mono: boolean,
	balance: number,
	sing_along: boolean,
	speed: number,
	equalizer: Equalizer,
	output: string,
	outputs: { { id: string, name: string } }?,
	autoplay: boolean,
	fewer_repeats: boolean,
	cache: boolean,
	cache_limit_mb: number,
	cache_used: number?,
	cache_clearing: boolean,
	local_files: string?,
	start_with_mac: boolean,
	menu_bar: boolean,
	notify: boolean,
	spotify_links: boolean,
	shortcuts: { Shortcut },
	proxy: Proxy,
}

-- As Spotium comes, for the demo and the tests: the app's are there before
-- the interface runs.
M.look = ui.shared(
	"look",
	{
		follow = "system",
		light = "spotium",
		dark = "spotium",
		accent = "theme",
		accent_everywhere = false,
		glass = true,
		reduce_motion = false,
		tint = true,
		size = 1,
		compact = false,
		font = "",
		text_size = 13,
		lyrics_font = "",
		lyrics_size = 32,
		lyrics_width = 0,
	} :: Look
)
M.themes = ui.shared("themes", nil :: Themes?)
M.fonts = ui.shared("fonts", nil :: { string }?)
M.settings = ui.shared("settings", nil :: Settings?)
M.version = ui.shared("version", nil :: string?)

-- Whether the open page has no songs to sort or filter: it is empty, or it
-- did not load.
function M.bare(): boolean
	local page = M.page:get()
	return page ~= nil and (page.error ~= nil or (page.total == 0 and page.filter == "" and not page.loading))
end

-- Who answers the actions: the app, by `ui.invoke`. The demo and the tests
-- put their own here before anything is shown.
local answer: (name: string, arg: any?) -> () = function(name, arg)
	ui.invoke(name, arg)
end

function M.answer_with(f: (name: string, arg: any?) -> ())
	answer = f
end

function M.send(name: string, arg: { [string]: any }?)
	answer(name, arg)
end

-- Sends an action the app may not have yet, and says whether it has it.
function M.offer(name: string, arg: { [string]: any }?): boolean
	return (pcall(answer, name, arg))
end

return M
