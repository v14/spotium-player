-- The rest of the demo's Spotify: albums, artists and podcasts for every
-- song in it, Home, what a search finds, lyrics, devices and friends. All
-- of it is invented.

local B = require("../bridge")
local data = require("./data")

local M = {}

local COLORS = {
	"#367872", "#be11ae", "#437686", "#b94653", "#d98a10", "#286c93", "#6d6d5b", "#bf0831", "#217554", "#c9861c", "#9177a9", "#367a5b",
	"#9c3f56", "#c0433e", "#329f8c", "#ba1e53", "#7d8fa5", "#73495e", "#b97306", "#a388ab", "#8f9f58", "#de5c0c", "#d07a18", "#5c5d64",
}

local FIRST, LAST, ARTISTS = data.FIRST, data.LAST, data.ARTISTS

local function color(cover: number): string
	return COLORS[(cover - 1) % #COLORS + 1]
end

-- The colour of a picture of the demo.
function M.color(image: string?): string?
	local cover = tonumber((image or ""):match("cover%-(%d+)"))
	return if cover then color(cover) else nil
end

local function page(uri: string, kind: any, title: string, cover: number?, count: number): B.Page
	return {
		uri = uri,
		kind = kind,
		title = title,
		image = if cover then data.cover(cover) else nil,
		color = if cover then color(cover) else nil,
		total = count,
		loading = true,
		filter = "",
		sort = "custom",
		descending = false,
	}
end

-- Cards ------------------------------------------------------------------

local saved: { [string]: boolean } = {}

function M.is_saved(uri: string): boolean
	return saved[uri] == true
end

function M.save(uri: string, on: boolean)
	saved[uri] = on
end

local function year(a: number, r: number): number
	return 2008 + (a * 5 + r * 7) % 18
end

local function album(a: number, r: number, line: string?): B.Card
	local uri = `spotify:album:demo{a}x{r}`
	return {
		id = uri,
		uri = uri,
		kind = "album",
		title = `{FIRST[a]} {LAST[r]}`,
		subtitle = line or ARTISTS[a],
		image = data.cover(a + r),
		round = false,
		saved = M.is_saved(uri),
	}
end

local function artist(a: number): B.Card
	local uri = `spotify:artist:demo{a}`
	return {
		id = uri,
		uri = uri,
		kind = "artist",
		title = ARTISTS[a],
		subtitle = "Artist",
		image = if a == 8 then nil else data.cover(a + 11),
		round = true,
		saved = M.is_saved(uri),
	}
end

local SHOWS = {
	{ name = "The Long Way Home", by = "Harbour Audio" },
	{ name = "Slow News", by = "Eleni Marchetti" },
	{ name = "How Rooms Sound", by = "Oskar Lindqvist" },
	{ name = "Two Cooks, One Stove", by = "Kitchen Radio" },
	{ name = "Notes From a Small Boat", by = "Ines Valadares" },
	{ name = "Tuesday Is a Good Day", by = "June Abernathy" },
}
local TOPICS = {
	"The bridge nobody wanted", "A letter from the lighthouse", "What the tide left", "Forty years of the same soup", "The last night train",
	"Why old rooms sound better", "A map drawn from memory", "The man who fixed the clock", "Rain, and what it does to radio", "The town that moved uphill",
}

local function show(n: number): B.Card
	local uri = `spotify:show:demo{n}`
	return {
		id = uri,
		uri = uri,
		kind = "show",
		title = SHOWS[n].name,
		subtitle = SHOWS[n].by,
		image = data.cover(n * 4 + 1),
		round = false,
		saved = M.is_saved(uri),
	}
end

local function episode(n: number, i: number): B.Card
	return {
		id = `episode-{n}-{i}`,
		uri = `spotify:episode:demo{n}x{i}`,
		kind = "episode",
		title = TOPICS[(n * 3 + i) % #TOPICS + 1],
		subtitle = `{SHOWS[n].name} · {18 + (n * 7 + i * 11) % 40} min`,
		image = data.cover(n * 4 + 1),
		round = false,
	}
end

local MIXES = {
	{ name = "Late kitchen mix", line = "Marlow Finch, Low Harbour, Ada Moreau and more" },
	{ name = "Rain on the window mix", line = "Isolde Vane, Halcyon Drive, June Abernathy and more" },
	{ name = "First coffee", line = "Soft guitars and slow drums" },
	{ name = "Long drive mix", line = "The Night Ferries, Glasshouse, Velour Static and more" },
	{ name = "Brass at midnight", line = "Oskar Lindqvist Trio, Pilar Ocampo and more" },
	{ name = "Found this week", line = "Thirty songs you have not heard, chosen for you" },
	{ name = "Old favourites", line = "Songs you had on repeat a while ago" },
}

local function mix(n: number): B.Card
	return {
		id = `mix-{n}`,
		uri = `spotify:playlist:mix{n}`,
		kind = "playlist",
		title = MIXES[n].name,
		subtitle = MIXES[n].line,
		image = data.cover(n * 3 + 2),
		round = false,
	}
end

local function playlist(item: B.Playlist): B.Card
	return {
		id = item.uri,
		uri = item.uri,
		kind = if item.uri == B.LIKED then "liked" elseif item.uri == B.LOCAL then "local" else "playlist",
		title = item.name,
		subtitle = `Playlist · {item.owner or "Robin"}`,
		image = item.image,
		round = false,
	}
end

for i = 1, 14 do
	saved[`spotify:album:demo{i * 3 % #ARTISTS + 1}x{i * 7 % #LAST + 1}`] = true
end
for i = 1, 11 do
	saved[`spotify:artist:demo{i * 2}`] = true
end
for i = 1, 3 do
	saved[`spotify:show:demo{i}`] = true
end

M.library = { albums = {}, artists = {}, shows = {} } :: { [string]: { B.Card } }
for i = 1, 14 do
	local a = i * 3 % #ARTISTS + 1
	table.insert(M.library.albums, album(a, i * 7 % #LAST + 1, `Album · {ARTISTS[a]}`))
end
for i = 1, 11 do
	table.insert(M.library.artists, artist(i * 2))
end
for i = 1, 3 do
	table.insert(M.library.shows, show(i))
end

-- Pages ------------------------------------------------------------------

local function releases(a: number): { B.Shelf }
	local albums, singles, on = {}, {}, {}
	for i = 1, 9 do
		local r = (a * 5 + i * 3) % #LAST + 1
		table.insert(albums, album(a, r, `{year(a, r)} · Album`))
	end
	for i = 1, 7 do
		local r = (a * 11 + i * 5) % #LAST + 1
		table.insert(singles, album(a, r, `{year(a, r)} · {if i % 3 == 0 then "EP" else "Single"}`))
	end
	for i = 1, 6 do
		on[i] = mix(i)
	end
	return {
		{ id = "albums", title = "Albums", items = albums },
		{ id = "singles", title = "Singles and EPs", items = singles },
		{ id = "on", title = "Appears on", items = on },
	}
end

-- A page for a uri the lists don't hold, made up from its name.
function M.source(uri: string): data.Source?
	local known = data.sources[uri]
	if known then
		return known
	end
	local out: any = nil
	local a, r = uri:match("^spotify:album:demo(%d+)x(%d+)$")
	local who = tonumber(uri:match("^spotify:artist:demo(%d+)$"))
	local podcast = tonumber(uri:match("^spotify:show:demo(%d+)$"))
	local mixed = tonumber(uri:match("^spotify:playlist:mix(%d+)$"))
	if a and r then
		local by, record = tonumber(a) :: number, tonumber(r) :: number
		local count = if record % 4 == 1 then 22 else 8 + (by + record) % 6
		local p = page(uri, "album", `{FIRST[by]} {LAST[record]}`, by + record, count)
		p.owner, p.owner_image, p.year = ARTISTS[by], data.cover(by + 11), tostring(year(by, record))
		p.artist_uri = `spotify:artist:demo{by}`
		p.saved = M.is_saved(uri)
		out = { page = p, seed = 4000 + by * 40 + record, count = count }
	elseif who and ARTISTS[who] then
		local p = page(uri, "artist", ARTISTS[who], if who == 8 then nil else who + 11, 10)
		if who % 2 == 1 then
			p.header_image = `demo/covers/header-0{who // 2 % 2 + 1}.jpg`
		end
		p.saved = M.is_saved(uri)
		local related = {}
		for i = 1, 8 do
			related[i] = artist((who + i * 5) % #ARTISTS + 1)
		end
		out = {
			page = p,
			seed = 6000 + who,
			count = 10,
			artist = {
				uri = uri,
				following = p.saved,
				listeners = 48211 + who * who * 90317,
				releases = releases(who),
				related = related,
			},
		}
	elseif podcast and SHOWS[podcast] then
		local count = 34 + podcast * 9
		local p = page(uri, "show", SHOWS[podcast].name, podcast * 4 + 1, count)
		p.owner, p.saved = SHOWS[podcast].by, M.is_saved(uri)
		p.description = "Small stories told slowly, one a week. Good for a walk, a commute, or the washing up."
		out = { page = p, seed = 7000 + podcast, count = count }
	elseif mixed and MIXES[mixed] then
		local p = page(uri, "playlist", MIXES[mixed].name, mixed * 3 + 2, 50)
		p.owner, p.saved, p.description = "Spotium demo", false, MIXES[mixed].line
		out = { page = p, seed = 8000 + mixed, count = 50 }
	end
	if out then
		data.sources[uri] = out
	end
	return out
end

-- The rows of an album, an artist and a podcast, made from plain songs.
function M.finish(from: data.Source, rows: { B.Row })
	local it = from.page
	for i, row in rows do
		if it.kind == "album" then
			local by, record = it.uri:match("demo(%d+)x(%d+)$")
			row.artists, row.artist_uri, row.by = it.owner, `spotify:artist:demo{by}`, nil
			row.album, row.album_uri, row.image, row.added = it.title, it.uri, it.image, nil
			row.plays = 1000 + (i * 7919 * tonumber(record) :: number) % 9000000
			row.disc = if #rows > 20 then (if i <= 12 then 1 else 2) else nil
		elseif it.kind == "artist" then
			row.artists, row.artist_uri, row.by, row.added, row.playable = it.title, it.uri, nil, nil, true
			row.plays = 91234567 // (i * i) + i * 1213
		elseif it.kind == "show" then
			row.uri = `spotify:episode:{it.uri:match("(%d+)$")}x{i}`
			row.name = `{#rows - i + 1}. {TOPICS[(i * 7 + #it.title) % #TOPICS + 1]}`
			row.artists, row.artist_uri, row.by, row.album, row.album_uri = it.title, it.uri, nil, nil, nil
			row.image, row.liked, row.explicit = data.cover(i % 24 + 1), nil, false
			row.added = if i == 1 then "2 days ago" elseif i < 5 then `{i - 1} week{if i == 2 then "" else "s"} ago` else (os.date("%d %b %Y", os.time() - (i - 1) * 604800) :: string):gsub("^0", "")
			row.duration_ms = (14 + (i * 13) % 50) * 60000
		elseif from.shared then
			local mine = i % 3 ~= 0
			row.added_by = { name = if mine then "Robin" else "Noor Haddad", image = data.cover(if mine then 9 else 20) }
		end
	end
end

-- Home ---------------------------------------------------------------------

function M.home(): { recent: { B.Card }, shelves: { B.Shelf } }
	local recent = { playlist({ id = "liked", uri = B.LIKED, name = "Liked Songs", depth = 0, folder = false }) }
	for _, item in data.playlists do
		if not item.folder and #recent < 8 then
			table.insert(recent, playlist(item))
		end
	end
	local mixes, albums, artists, shows = {}, {}, {}, {}
	for i = 1, #MIXES do
		mixes[i] = mix(i)
	end
	for i = 1, 14 do
		albums[i] = album((i * 7) % #ARTISTS + 1, (i * 4) % #LAST + 1)
	end
	for i = 1, 10 do
		artists[i] = artist((i * 5) % #ARTISTS + 1)
	end
	for i = 1, #SHOWS do
		shows[i] = show(i)
	end
	return {
		recent = recent,
		shelves = {
			{ id = "made", title = "Made for Robin", items = mixes },
			{ id = "new", title = "New releases for you", items = albums },
			{ id = "artists", title = "Artists you might like", items = artists },
			{ id = "shows", title = "Podcasts for the walk home", items = shows },
		},
	}
end

-- Search --------------------------------------------------------------------

local pool: { B.Row } = {}

function M.search(text: string): B.Search
	local out: B.Search = {
		text = text,
		loading = false,
		songs = {},
		artists = {},
		albums = {},
		playlists = {},
		shows = {},
		episodes = {},
	}
	if #pool == 0 then
		pool = data.songs(4321, 900)
	end
	local find = text:lower():match("^%s*(.-)%s*$") :: any
	local function has(...: string?): boolean
		for _, word in { ... } :: { string } do
			if word:lower():find(find, 1, true) then
				return true
			end
		end
		return false
	end
	for a, name in ARTISTS do
		if has(name) then
			table.insert(out.artists, artist(a))
		end
		for r = 1, #LAST do
			if #out.albums < 14 and has(name, `{FIRST[a]} {LAST[r]}`) then
				table.insert(out.albums, album(a, r))
			end
		end
	end
	for _, row in pool do
		if #out.songs < 50 and has(row.name, row.artists) then
			local song: any = table.clone(row)
			song.id = `s{#out.songs}`
			song.position = #out.songs
			song.added = nil
			table.insert(out.songs, song)
		end
	end
	for _, item in data.playlists do
		if not item.folder and has(item.name) then
			table.insert(out.playlists, playlist(item))
		end
	end
	for i, one in MIXES do
		if has(one.name, one.line) then
			table.insert(out.playlists, mix(i))
		end
	end
	for i, one in SHOWS do
		if has(one.name, one.by) then
			table.insert(out.shows, show(i))
			for e = 1, 3 do
				table.insert(out.episodes, episode(i, e))
			end
		end
	end
	out.top = out.artists[1] or out.albums[1] or out.playlists[1] or out.shows[1]
	return out
end

-- Lyrics --------------------------------------------------------------------

local WORDS = {
	"I left the porch light on for no one", "The kettle sang before the birds", "You wrote your name along the window", "And let the cold take back the words",
	"", "So leave the radio on", "Somewhere between two stations", "There is a song that nobody finished", "And it sounds like home",
	"We drove until the map ran out of paper, and kept on going by the shape of the hills", "Your hand out of the window, counting the lamps",
	"You said the sea was only sleeping", "I said that I was only tired", "", "So leave the radio on", "Somewhere between two stations",
	"There is a song that nobody finished", "And it sounds like home", "", "Now it is late and the street is quiet", "Every house a small blue square",
	"I hear you laughing in the kitchen", "Though I know there is no one there", "", "So leave the radio on", "Leave the radio on",
	"There is a song that nobody finished", "And it sounds like home",
}

function M.lyrics(uri: string, length: number): B.Lyrics
	local pick = (tonumber(uri:match("(%d+)$")) or 0) % 10
	if pick == 7 then
		return { uri = uri, status = "none", synced = false, lines = {} }
	end
	local lines = {}
	for i, text in WORDS do
		lines[i] = { ms = if pick == 5 then nil else 2500 + (i - 1) * math.min((length - 8000) // #WORDS, 4600), text = text }
	end
	return { uri = uri, status = "ready", synced = pick ~= 5, lines = lines }
end

-- Devices and friends ---------------------------------------------------------

M.devices = {
	{ id = "here", name = "Robin’s MacBook", kind = "computer", active = true, here = true },
	{ id = "kitchen", name = "Kitchen speaker", kind = "speaker", active = false, here = false },
	{ id = "phone", name = "Robin’s phone", kind = "phone", active = false, here = false },
	{ id = "tv", name = "Living room TV with an unreasonably long name", kind = "tv", active = false, here = false },
} :: { B.Device }

local PEOPLE = { "Noor Haddad", "Emeka Obi", "Sanna Virtanen", "Alexandria Montgomery-Featherstonehaugh", "Tomo", "נועה לוי" }
local AGO = { 40, 60 * 7, 60 * 52, 3600 * 5, 3600 * 26, 3600 * 24 * 6 }

function M.friends(): { B.Friend }
	local rows = data.songs(990, #PEOPLE)
	local out = {}
	for i, name in PEOPLE do
		local row = rows[i]
		out[i] = {
			id = `friend-{i}`,
			name = name,
			image = if i == 3 then nil else data.cover(i * 3 + 7),
			song = row.name :: string,
			artists = row.artists :: string,
			uri = row.uri :: string,
			playing = i <= 2,
			context = row.album_uri,
			context_name = row.album,
			at = (os.time() - AGO[i]) * 1000,
		}
	end
	return out
end

return M
