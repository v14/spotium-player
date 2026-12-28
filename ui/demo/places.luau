-- The demo's stand-in for docs/bridge/pages.md: every kind of place, what
-- comes at a page's end, and the tools, with invented things in them.

local B = require("../bridge")
local data = require("./data")
local world = require("./world")

local M = {}

type Later = (ms: number, run: () -> ()) -> () -> ()
type Answers = { [string]: (arg: any) -> () }

local ARTISTS, FIRST, LAST = data.ARTISTS, data.FIRST, data.LAST
local DAY = 86400
local MONTHS = { "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December" }
local WEEK = { "Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat" }

local function copy(of: any, changes: any): any
	local out = table.clone(of)
	for key, value in changes do
		out[key] = value
	end
	return out
end

local function date(days: number): any
	return os.date("*t", os.time() + days * DAY)
end

local function short(days: number): string
	local at = date(days)
	return `{at.day} {MONTHS[at.month]:sub(1, 3)} {at.year}`
end

local function card(kind: string, uri: string, title: string, subtitle: string?, cover: number?, changes: any?): any
	return copy({
		id = uri,
		uri = uri,
		kind = kind,
		title = title,
		subtitle = subtitle,
		image = if cover then data.cover(cover) else nil,
		round = kind == "artist" or kind == "person",
	}, changes or {})
end

local function section(id: string, title: string?, style: string, items: { any }, changes: any?): any
	return copy({ id = id, title = title, style = style, items = items, rest = false, loading = false }, changes or {})
end

local function songs(id: string, title: string?, seed: number, count: number, change: ((row: any, i: number) -> ())?): any
	local rows: { any } = data.songs(seed, count) :: any
	for i, row in rows do
		row.id = `{id}-{i}`
		row.added = nil
		if change then
			change(row, i)
		end
	end
	return section(id, title, "songs", {}, { rows = rows })
end

local function many(count: number, make: any): { any }
	local out = {}
	for i = 1, count do
		out[i] = make(i)
	end
	return out
end

local function artist(i: number, line: string?): any
	local a = (i - 1) % #ARTISTS + 1
	return card("artist", `spotify:artist:demo{a}`, ARTISTS[a], line or "Artist", if a == 8 then nil else a + 11)
end

local function album(i: number, line: string?, changes: any?): any
	local a, r = (i * 7) % #ARTISTS + 1, (i * 4) % #LAST + 1
	return card("album", `spotify:album:demo{a}x{r}`, `{FIRST[a]} {LAST[r]}`, line or ARTISTS[a], a + r, changes)
end

local SHOWS: { any } = world.home().shelves[4].items :: any
local MIXES: { any } = world.home().shelves[1].items :: any

local function show(i: number): any
	return table.clone(SHOWS[(i - 1) % #SHOWS + 1])
end

local TALKS = {
	"The bridge nobody wanted", "A letter from the lighthouse", "What the tide left", "Forty years of the same soup", "The last night train",
	"Why old rooms sound better", "A map drawn from memory", "The man who fixed the clock", "Rain, and what it does to radio", "The town that moved uphill",
}

local function episode(i: number): any
	local from = show(i)
	local length = (18 + i * 11 % 60) * 60000
	return card("episode", `spotify:episode:demo{i}`, TALKS[(i - 1) % #TALKS + 1], from.title, i * 4 + 1, {
		at = (os.time() - i * 3 * DAY) * 1000,
		duration_ms = length,
		progress_ms = if i % 4 == 2 then length * 0.4 elseif i % 4 == 0 then length else nil,
		finished = i % 4 == 0,
	})
end

local function concert(i: number, title: string?): any
	local at = date(i * 6 + 2)
	local halls = { "Paradiso, Amsterdam", "TivoliVredenburg, Utrecht", "Doornroosje, Nijmegen", "The Tide Room, Rotterdam" }
	return card("concert", `spotify:concert:demo{i}`, title or ARTISTS[(i * 5) % #ARTISTS + 1], halls[i % #halls + 1], i + 3, {
		detail = `{WEEK[at.wday]} {at.day} {MONTHS[at.month]:sub(1, 3)} {at.year}, {19 + i % 3}:{if i % 2 == 0 then "00" else "30"}`,
		at = (os.time() + (i * 6 + 2) * DAY) * 1000,
	})
end

local function person(i: number): any
	local names = { "Noor Haddad", "Emeka Obi", "Sanna Virtanen", "Alexandria Montgomery-Featherstonehaugh", "Tomo", "נועה לוי", "June Park", "Ravi" }
	return card("person", `spotify:user:demo{i}`, names[(i - 1) % #names + 1], "Profile", if i % 3 == 0 then nil else i * 3 + 7)
end

local GENRES = {
	{ "Music", "#dc148c" }, { "Podcasts", "#006450" }, { "Live events", "#8400e7" }, { "Made for you", "#1e3264" }, { "New releases", "#608108" },
	{ "Pop", "#477d95" }, { "Hip-hop", "#477d95" }, { "Rock", "#e91429" }, { "Late night", "#1e3264" }, { "Indie", "#e91429" }, { "Folk & acoustic", "#bc5900" },
	{ "Jazz", "#8d67ab" }, { "Ambient", "#477d95" }, { "Classical", "#7d4b32" }, { "Electronic", "#0d73ec" }, { "Soul", "#dc148c" }, { "Focus", "#503750" },
	{ "Sleep", "#1e3264" }, { "Dinner", "#ba5d07" }, { "In the car", "#e8115b" }, { "Travel", "#0d73ec" }, { "Charts", "#8d67ab" }, { "Blues", "#477d95" }, { "Reggae", "#006450" },
}

local STORY = "Low Harbour began in a boathouse with one microphone and a kettle that would not stop singing. The first record was made in a winter without heating, and one hears it: the songs move slowly, and somebody is always putting a coat on.\n\nSince then there have been five more, a film score, and a long silence that ended last spring. They still record in the boathouse. The kettle is on every album.\n\n"
	.. "“We wanted songs that leave the door open,” says one of them. “You can walk in halfway through and still know where you are.” On stage they are seven, with borrowed brass, and no two evenings have the same order."

local WORDS = "This week we go back to the bridge that was drawn eleven times, built twice and never opened. An engineer, a ferryman and a woman who kept the plans under her bed tell what happened.\n\nThe music in this episode was made for it by Low Harbour."

-- What each address has ---------------------------------------------------

local RANGE: { [string]: number } = { month = 0, half = 1, year = 2, week = 3, all = 4 }

local function choice(id: string, options: { { string } }, selected: string, label: string?): any
	return { id = id, label = label, selected = selected, options = many(#options, function(i: number)
		return { id = options[i][1], label = options[i][2] }
	end) }
end

type Made = (picked: (id: string, usual: string) -> string, uri: string) -> any

local MADE: { [string]: Made } = {
	browse = function()
		return {
			title = "Browse all",
			sections = {
				section("browse", nil, "tiles", many(#GENRES, function(i: number)
					return card("genre", if i == 2 then "spotify:podcastcharts" elseif i == 3 then "spotify:concerts" else `spotify:page:demo{i}`, GENRES[i][1], nil, i + 2, { color = GENRES[i][2] })
				end)),
			},
		}
	end,
	genre = function(_, uri)
		local i = tonumber(uri:match("(%d+)$")) or 1
		return {
			title = GENRES[i][1],
			color = GENRES[i][2],
			sections = {
				section("popular", "Popular playlists", "shelf", many(7, function(n: number)
					return table.clone(MIXES[n])
				end), { more = "spotify:section:popular" }),
				section("moods", "Moods", "tiles", many(8, function(n: number)
					local one = GENRES[(i + n * 2) % #GENRES + 1]
					return card("genre", `spotify:page:demo{(i + n * 2) % #GENRES + 1}`, one[1], nil, n + 6, { color = one[2] })
				end)),
				section("new", "New albums", "shelf", many(12, album), { more = "spotify:section:new" }),
				section("artists", "Artists", "shelf", many(10, artist)),
			},
		}
	end,
	section = function(_, uri)
		local home = uri:match("^spotify:home:(.+)$")
		if home then
			for _, shelf in world.home().shelves do
				if shelf.id == home then
					return { title = shelf.title, sections = { section("all", nil, "grid", shelf.items :: any) } }
				end
			end
		end
		return { title = "New albums", sections = { section("all", nil, "grid", many(24, album), { rest = true }) } }
	end,
	charts = function()
		return { title = "Podcast charts", sections = { section("charts", "Top podcasts", "grid", many(#SHOWS, show)), section("episodes", "Top episodes", "list", many(8, episode)) } }
	end,
	whats_new = function(picked)
		local kind = picked("kind", "all")
		local fresh, before = {}, {}
		for i = 1, 14 do
			local it = if i % 3 == 0 then episode(i) else album(i, `{ARTISTS[(i * 7) % #ARTISTS + 1]} · {if i % 2 == 0 then "Single" else "Album"}`, { at = (os.time() - i * DAY) * 1000 })
			local talk = it.kind == "episode"
			it.at = (os.time() - i * DAY) * 1000
			if kind == "all" or (kind == "podcasts") == talk then
				it.fresh = i <= 4
				table.insert(if i <= 4 then fresh else before, it)
			end
		end
		return {
			title = "What's New",
			subtitle = "From the artists and podcasts you follow",
			choices = { choice("kind", { { "all", "All" }, { "music", "Music" }, { "podcasts", "Podcasts" } }, kind) },
			sections = { section("new", "New", "list", fresh), section("earlier", "Earlier", "list", before) },
		}
	end,
	recents = function()
		local days = { "Today", "Yesterday", "Friday 18 December" }
		return {
			title = "Recently played",
			sections = many(#days, function(i: number)
				return songs(`day-{i}`, days[i], 300 + i, 9 + i * 4, function(row, n)
					local past = 1430 - n * 17
					row.added = string.format("%02d:%02d", past // 60, past % 60)
				end)
			end),
		}
	end,
	top = function(picked)
		local span = picked("span", "month")
		local seed = RANGE[span]
		return {
			title = "Your top artists and songs",
			choices = { choice("span", { { "month", "Last 4 weeks" }, { "half", "Last 6 months" }, { "year", "Last 12 months" } }, span) },
			playable = true,
			saveable = true,
			sections = {
				section("artists", "Top artists", "shelf", many(12, function(i: number)
					return artist(i * 5 + seed)
				end)),
				songs("songs", "Top songs", 500 + seed, 50),
			},
		}
	end,
	stats = function(picked)
		local span = picked("span", "month")
		local seed = RANGE[span]
		return {
			title = "Your listening",
			text = "Counts what you play in Spotium on this computer.",
			choices = { choice("span", { { "week", "Last 7 days" }, { "month", "Last 30 days" }, { "year", "Last 365 days" }, { "all", "All time" } }, span) },
			facts = {
				{ label = "Songs played", value = tostring(412 + seed * 977) },
				{ label = "Different songs", value = tostring(188 + seed * 301) },
				{ label = "Time", value = `{23 + seed * 51} h 14 min` },
				{ label = "Days in a row", value = "9" },
			},
			sections = {
				songs("songs", "Top songs", 520 + seed, 20, function(row, i)
					row.plays = 64 // i + 3
				end),
				section("artists", "Top artists", "shelf", many(10, function(i: number)
					return artist(i * 3 + seed, `{90 // i + 2} plays`)
				end)),
				section("albums", "Top albums", "shelf", many(10, function(i: number)
					return album(i + seed, nil, { detail = `{70 // i + 2} plays` })
				end)),
			},
		}
	end,
	episodes = function()
		return { title = "Your Episodes", sections = { section("episodes", nil, "list", many(16, episode)) } }
	end,
	discography = function(picked, uri)
		local a = tonumber(uri:match("demo(%d+)")) or 1
		local group, order = picked("group", "all"), picked("order", "newest")
		local kinds = { "Album", "Single", "EP", "Album" }
		local items = {}
		for i = 1, 40 do
			local kind = kinds[i % 4 + 1]
			local fits = group == "all" or (group == "albums" and kind == "Album") or (group == "singles" and kind ~= "Album")
			if fits then
				local r = (i * 3) % #LAST + 1
				table.insert(items, card("album", `spotify:album:demo{a}x{r}`, `{FIRST[(a + i) % #FIRST + 1]} {LAST[r]}`, `{kind} · {2025 - i // 3}`, a + r, { id = `d{i}` }))
			end
		end
		if order == "oldest" then
			for i = 1, #items // 2 do
				items[i], items[#items - i + 1] = items[#items - i + 1], items[i]
			end
		elseif order == "name" then
			table.sort(items, function(x: any, y: any)
				return x.title < y.title
			end)
		end
		return {
			title = ARTISTS[a],
			image = data.cover(a + 11),
			round = true,
			choices = {
				choice("group", { { "all", "All" }, { "albums", "Albums" }, { "singles", "Singles and EPs" }, { "compilations", "Compilations" } }, group),
				choice("order", { { "newest", "Newest first" }, { "oldest", "Oldest first" }, { "name", "Name" } }, order, "Sort by"),
			},
			empty = "No releases of this kind",
			sections = if #items > 0 then { section("releases", nil, "grid", items) } else {},
		}
	end,
	about = function(_, uri)
		local a = tonumber(uri:match("demo(%d+)")) or 1
		return {
			title = ARTISTS[a],
			image = data.cover(a + 11),
			round = true,
			text = STORY:gsub("Low Harbour", ARTISTS[a]),
			facts = {
				{ label = "Monthly listeners", value = "4,218,904" },
				{ label = "Followers", value = "1,870,331" },
				{ label = "In the world", value = "#412" },
				{ label = "Utrecht, NL", value = "61,200 listeners" },
				{ label = "Lisbon, PT", value = "48,771 listeners" },
				{ label = "Montréal, CA", value = "40,016 listeners" },
				{ label = "Osaka, JP", value = "33,402 listeners" },
			},
			links = {
				{ title = "Instagram", url = "https://example.com/i" },
				{ title = "Wikipedia", url = "https://example.com/w" },
			},
			pictures = { "demo/covers/header-02.jpg", data.cover(a + 4), data.cover(a + 7), data.cover(a + 9), data.cover(a + 2) },
		}
	end,
	liked_songs = function(_, uri)
		local a = tonumber(uri:match("demo(%d+)")) or 1
		return {
			title = ARTISTS[a],
			image = data.cover(a + 11),
			round = true,
			playable = true,
			saveable = true,
			facts = { { label = "Songs", value = "18" }, { label = "Length", value = "1 h 7 min" } },
			sections = { songs("songs", nil, 700 + a, 18, function(row)
				row.artists, row.by, row.liked = ARTISTS[a], nil, true
			end) },
		}
	end,
	song = function(_, uri)
		local of = uri:gsub(":page$", "")
		local one = data.songs(#of * 31, 1)[1] :: any
		one.uri, one.id, one.added, one.explicit = of, "song", nil, false
		return {
			title = one.name,
			subtitle = one.artists,
			image = one.image,
			color = world.color(one.image),
			facts = { { label = "Album", value = one.album }, { label = "Released", value = "14 Mar 2023" }, { label = "Plays", value = "38,204,116" } },
			sections = {
				section("song", nil, "songs", {}, { rows = { one } }),
				section("artists", "Artists", "shelf", { artist(3), artist(6) }),
				songs("like_this", "Recommended", 811, 10),
				section("more_by", `More by {ARTISTS[3]}`, "shelf", many(9, album), { more = "spotify:artist:demo3:discography" }),
			},
		}
	end,
	credits = function()
		local function somebody(i: number, role: string): any
			local known = i % 3 ~= 0
			return card("credit", if known then `spotify:artist:demo{i}` else "", ARTISTS[i], role, if known then i + 11 else nil, { id = `c{i}`, round = true })
		end
		return {
			title = "Credits",
			subtitle = "Leave the Radio On",
			facts = { { label = "Source", value = "Harbour Records" } },
			sections = {
				section("performers", "Performers", "list", { somebody(3, "Main artist"), somebody(5, "Vocals, guitar"), somebody(6, "Cello") }),
				section("writers", "Writers", "list", { somebody(3, "Composer, lyricist"), somebody(9, "Composer") }),
				section("other", "Other", "list", { somebody(12, "Mastering engineer") }),
			},
		}
	end,
	episode = function(_, uri)
		local of = uri:gsub(":page$", "")
		local titles = { "Before the bridge", "The first drawing", "Ferrymen against engineers", "The night of the flood", "What is left of it" }
		local from = show(1)
		return {
			title = TALKS[1],
			subtitle = from.title,
			image = from.image,
			color = world.color(from.image),
			text = WORDS,
			facts = { { label = "Released", value = short(-4) }, { label = "Length", value = "48 min" } },
			sections = {
				section("chapters", "Chapters", "list", many(#titles, function(i: number)
					return card("chapter", of, titles[i], nil, nil, { id = `ch{i}`, seek_to = (i - 1) * 9 * 60000 + (i - 1) * 21000 })
				end)),
				section("show", "Podcast", "list", { from }),
			},
		}
	end,
	profile = function(_, uri)
		local i = tonumber(uri:match("(%d+)$")) or 1
		local one = person(i)
		return {
			title = one.title,
			subtitle = "Profile",
			image = one.image,
			round = true,
			sections = {
				section("playlists", "Public playlists", "shelf", many(6, function(n: number)
					return copy(MIXES[n], { subtitle = `{n * 7} followers` })
				end)),
				section("people", "People", "list", {
					card("person", `{uri}:followers`, "Followers", "214", nil, { round = true }),
					card("person", `{uri}:following`, "Following", "31", nil, { round = true }),
				}),
				section("artists", "Recently played artists", "shelf", many(8, artist)),
			},
		}
	end,
	people = function(_, uri)
		return { title = if uri:find("followers$") then "Followers" else "Following", sections = { section("people", nil, "list", many(8, person)) } }
	end,
	concerts = function(picked, uri)
		local a = tonumber(uri:match("^spotify:artist:demo(%d+)"))
		local name = if a then ARTISTS[a] else nil
		local near = many(5, function(i: number)
			return concert(i, name)
		end)
		local far = many(6, function(i: number)
			return concert(i + 5, name)
		end)
		return {
			title = name or "Concerts near you",
			subtitle = if name then "Concerts" else nil,
			image = if a then data.cover(a + 11) else nil,
			round = a ~= nil,
			choices = if a then nil else {
				choice("radius", { { "10", "10 km" }, { "25", "25 km" }, { "50", "50 km" }, { "100", "100 km" }, { "250", "250 km" } }, picked("radius", "50"), "Within"),
			},
			sections = { section("near", if a then "Near you" else "For you", "list", near), section("later", if a then "Elsewhere" else "January 2027", "list", far) },
		}
	end,
	concert = function(_, uri)
		local i = tonumber(uri:match("(%d+)$")) or 1
		local one = concert(i)
		return {
			title = one.title,
			subtitle = one.detail,
			image = one.image,
			color = world.color(one.image),
			facts = { { label = "Doors open", value = "19:00" }, { label = "Where", value = one.subtitle }, { label = "Age", value = "14 and over" } },
			links = {
				{ title = "Ticketshop", subtitle = "From €32", url = "https://example.com/tickets" },
				{ title = "The venue", subtitle = "Presale · From €29 · Code HARBOUR", url = "https://example.com/venue" },
			},
			sections = {
				section("line_up", "Line-up", "shelf", { artist(i * 5 + 1), artist(i + 2), artist(i + 9) }),
				section("venue", "Venue", "list", { card("venue", "spotify:venue:demo1", "Paradiso", "Weteringschans 6, Amsterdam") }),
				section("more", "More concerts", "list", many(4, function(n: number)
					return concert(n + 2)
				end)),
			},
		}
	end,
	venue = function()
		return {
			title = "Paradiso",
			subtitle = "Amsterdam · NL",
			image = data.cover(14),
			facts = { { label = "Address", value = "Weteringschans 6" } },
			sections = { section("concerts", "Concerts", "list", many(12, concert), { rest = true }) },
		}
	end,
	radio = function()
		return {
			title = "Leave the Radio On Radio",
			subtitle = `With {ARTISTS[3]}, {ARTISTS[6]} and more`,
			image = data.cover(4),
			color = world.color(data.cover(4)),
			playable = true,
			saveable = true,
			facts = { { label = "Songs", value = "50" }, { label = "Length", value = "3 h 12 min" } },
			sections = { songs("songs", nil, 901, 50), section("artists", "On this list", "shelf", many(10, artist)) },
		}
	end,
	new_songs = function()
		return {
			title = "New songs",
			subtitle = "From the artists you follow",
			playable = true,
			saveable = true,
			facts = { { label = "Songs", value = "300" }, { label = "Length", value = "17 h 40 min" } },
			sections = { songs("songs", nil, 950, 300), section("artists", "On this list", "shelf", many(10, artist)) },
		}
	end,
}

local EMPTY: { [string]: string } = {
	whats_new = "Nothing new from the artists and podcasts you follow",
	recents = "What you play shows up here",
	stats = "Play some music in Spotium, and its story shows up here",
	top = "Spotify has not seen enough of your listening yet",
	episodes = "Episodes you save show up here",
	concerts = "No concerts near here. Try another town or go further",
}

local EXACT: { [string]: string } = {
	["spotify:browse"] = "browse",
	["spotify:podcastcharts"] = "charts",
	["spotify:whats-new"] = "whats_new",
	["spotify:recents"] = "recents",
	["spotify:top"] = "top",
	["spotify:stats"] = "stats",
	["spotify:episodes"] = "episodes",
	["spotify:concerts"] = "concerts",
	["spotify:new-songs"] = "new_songs",
}
local LIKE = {
	{ "^spotify:page:", "genre" },
	{ "^spotify:section:", "section" },
	{ "^spotify:home:", "section" },
	{ ":discography$", "discography" },
	{ ":about$", "about" },
	{ "^spotify:artist:.+:liked$", "liked_songs" },
	{ "^spotify:artist:.+:concerts$", "concerts" },
	{ "^spotify:track:.+:page$", "song" },
	{ "^spotify:track:.+:credits$", "credits" },
	{ "^spotify:episode:.+:page$", "episode" },
	{ ":followers$", "people" },
	{ ":following$", "people" },
	{ "^spotify:user:", "profile" },
	{ "^spotify:concert:", "concert" },
	{ "^spotify:venue:", "venue" },
	{ "^spotify:radio:", "radio" },
}

function M.kind(uri: string): string?
	if EXACT[uri] then
		return EXACT[uri]
	end
	for _, one in LIKE do
		if uri:find(one[1]) then
			return one[2]
		end
	end
	return nil
end

-- What `demo.luau <name>` opens.
M.NAMES = {
	browse = "spotify:browse",
	genre = "spotify:page:demo12",
	section = "spotify:home:new",
	charts = "spotify:podcastcharts",
	whats_new = "spotify:whats-new",
	recents = "spotify:recents",
	top = "spotify:top",
	stats = "spotify:stats",
	episodes = "spotify:episodes",
	discography = "spotify:artist:demo6:discography",
	about = "spotify:artist:demo6:about",
	liked_songs = "spotify:artist:demo6:liked",
	song = "spotify:track:demo1:page",
	credits = "spotify:track:demo1:credits",
	episode = "spotify:episode:demo1:page",
	profile = "spotify:user:demo1",
	people = "spotify:user:demo1:followers",
	concerts = "spotify:concerts",
	concert = "spotify:concert:demo2",
	venue = "spotify:venue:demo1",
	radio = "spotify:radio:track:demo1",
	new_songs = "spotify:new-songs",
} :: { [string]: string }

local chosen: { [string]: string } = {}
local known: { [string]: any } = {}

local function make(uri: string, kind: string): any
	local function picked(id: string, usual: string): string
		return chosen[`{uri}#{id}`] or usual
	end
	local out = MADE[kind](picked, uri)
	-- `demo.luau <name> empty` shows a place with nothing in it.
	if ui.args[2] == "empty" then
		out.sections, out.facts, out.links, out.text, out.pictures = {}, {}, {}, nil, {}
	end
	out.uri, out.kind, out.loading = uri, kind, false
	out.sections = out.sections or {}
	out.empty = if #out.sections == 0 and out.text == nil then out.empty or EMPTY[kind] or "There is nothing here" else nil
	for _, name in { "facts", "links", "pictures", "choices" } do
		out[name] = out[name] or {}
	end
	return out
end

local TOWNS = { "Amsterdam", "Amersfoort", "Amstelveen", "Berlin", "Bergen", "Bristol", "Lisbon", "Lyon", "Osaka", "Rotterdam", "Utrecht" }
local town = "Amsterdam"

local function towns(text: string, loading: boolean, items: { any })
	B.towns:set({ text = text, loading = loading, selected = town, items = items })
end

-- Hooks this area into the demo's answers. `later` keeps the demo's time,
-- `song` finds a row by its address and `play` starts some rows.
function M.join(answers: Answers, later: Later, tools: { play: (uri: string, rows: { B.Row }, at: number) -> (), rows: () -> { B.Row } })
	local round = 0

	local function read(uri: string, kind: string, slow: number)
		round += 1
		local mine = round
		later(slow, function()
			if mine ~= round then
				return
			end
			-- `demo.luau <name> broken` fails until it is asked again.
			if ui.args[2] == "broken" and known[uri] == nil then
				known[uri] = false
				B.place:set(copy(B.place:peek(), { loading = false, error = "Spotify did not answer in time." }))
				return
			end
			known[uri] = make(uri, kind)
			B.place:set(known[uri])
		end)
	end

	-- Called whenever the demo has moved: shows the place that is open now.
	function M.moved(uri: string)
		local kind = M.kind(uri)
		B.more:set(nil)
		B.transcript:set(nil)
		if kind == nil then
			round += 1
			B.place:set(nil)
			return
		end
		if known[uri] then
			B.place:set(known[uri])
			return
		end
		local soon = make(uri, kind)
		B.place:set({
			uri = uri,
			kind = kind,
			title = soon.title,
			subtitle = soon.subtitle,
			image = soon.image,
			round = soon.round,
			color = soon.color,
			facts = {},
			links = {},
			pictures = {},
			choices = soon.choices,
			sections = {},
			loading = true,
			playable = soon.playable,
			saveable = soon.saveable,
		})
		if ui.args[2] ~= "loading" then
			read(uri, kind, 700)
		end
	end

	local function now(): any
		return B.place:peek()
	end

	local function patch(id: string, changes: any)
		local place = now()
		local sections = table.clone(place.sections)
		for i, one in sections do
			if one.id == id then
				sections[i] = copy(one, changes)
			end
		end
		known[place.uri] = copy(place, { sections = sections })
		B.place:set(known[place.uri])
	end

	answers.place_retry = function()
		B.place:set(copy(now(), { loading = true, error = "" }))
		local place = table.clone(now())
		place.error = nil
		B.place:set(place)
		read(place.uri, place.kind, 700)
	end
	answers.place_choose = function(arg)
		local place = now()
		chosen[`{place.uri}#{arg.id}`] = arg.option
		local choices = table.clone(place.choices)
		for i, one in choices do
			if one.id == arg.id then
				choices[i] = copy(one, { selected = arg.option })
			end
		end
		B.place:set(copy(place, { choices = choices, loading = true }))
		read(place.uri, place.kind, 400)
	end
	answers.place_more = function(arg)
		local place = now()
		for _, one in place.sections do
			if one.id == arg.id and one.rest and not one.loading then
				patch(arg.id, { loading = true })
				later(500, function()
					local later_place = now()
					if later_place == nil or later_place.uri ~= place.uri then
						return
					end
					local items = table.clone(one.items)
					for i = 1, 12 do
						table.insert(items, copy(one.items[i], { id = `{one.items[i].id}+{#items}` }))
					end
					patch(arg.id, { loading = false, items = items, rest = #items < 48 })
				end)
			end
		end
	end
	answers.place_play = function(arg)
		local rows, at = {}, 1
		for _, one in now().sections do
			for _, row in one.rows or {} do
				table.insert(rows, row)
				if row.uri == arg.uri then
					at = #rows
				end
			end
		end
		if #rows > 0 then
			tools.play(now().uri, rows, if arg.shuffle then data.dice(#rows)(#rows) else at)
		end
	end
	answers.place_save = function()
		local place = now()
		local uris = {}
		for _, one in place.sections do
			for _, row in one.rows or {} do
				table.insert(uris, row.uri)
			end
		end
		answers.playlist_new({ name = place.title, uris = uris })
	end
	answers.open_link = function(arg)
		local kind, id = arg.url:match("open%.spotify%.com/(%a+)/(%w+)")
		if kind then
			answers.open({ uri = `spotify:{kind}:{id}` })
		elseif arg.url:find("^spotify:") then
			answers.open({ uri = arg.url })
		else
			B.notice:set({ id = "link", text = "The demo does not open the browser", tone = "info" })
		end
	end
	answers.episode_play = function(arg)
		tools.play(arg.uri, { {
			id = arg.uri,
			position = 0,
			loaded = true,
			uri = arg.uri,
			name = TALKS[1],
			artists = show(1).title,
			image = show(1).image,
			duration_ms = 48 * 60000,
		} }, 1)
		if arg.ms then
			answers.seek({ ms = arg.ms })
		end
	end

	-- Home and Search
	answers.home_filter = function(arg)
		local home = B.home:peek()
		if home then
			B.home:set(copy(home, { filter = arg.id }))
			later(300, function()
				local shelves = {}
				for _, shelf in world.home().shelves do
					if arg.id == "all" or (arg.id == "podcasts") == (shelf.id == "shows") then
						table.insert(shelves, copy(shelf, { more = `spotify:home:{shelf.id}` }))
					end
				end
				B.home:set(copy(B.home:peek(), { shelves = shelves }))
			end)
		end
	end
	local home_shown = answers.home_shown
	answers.home_shown = function(arg)
		home_shown(arg)
		later(720, function()
			local home = B.home:peek()
			if home and not home.filters then
				local shelves = {}
				for i, shelf in home.shelves do
					shelves[i] = copy(shelf, { more = `spotify:home:{shelf.id}` })
				end
				B.home:set(copy(home, {
					shelves = shelves,
					filter = "all",
					filters = { { id = "all", label = "All" }, { id = "music", label = "Music" }, { id = "podcasts", label = "Podcasts" } },
				}))
			end
		end)
	end
	B.searches:set({ artist(6), album(5), table.clone(MIXES[2]), show(2), album(9) })
	answers.search_forget = function(arg)
		local out = {}
		for _, one in B.searches:peek() or {} do
			if one.uri ~= arg.uri then
				table.insert(out, one)
			end
		end
		B.searches:set(out)
	end
	answers.searches_clear = function()
		B.searches:set({})
	end
	local search = answers.search
	answers.search = function(arg)
		search(arg)
		later(400, function()
			local found: any = B.search:peek()
			if found and found.text == arg.text and not found.loading and found.rest == nil then
				B.search:set(copy(found, { rest = { songs = #found.songs >= 50, albums = #found.albums >= 14 } }))
			end
		end)
	end
	answers.search_more = function(arg)
		local found: any = B.search:peek()
		if found == nil or found.more or not (found.rest or {})[arg.kind] then
			return
		end
		B.search:set(copy(found, { more = arg.kind }))
		later(500, function()
			local again: any = B.search:peek()
			if again == nil or again.text ~= found.text then
				return
			end
			local out = table.clone(again[arg.kind])
			local had = #out
			for i = 1, math.min(had, 50) do
				out[had + i] = copy(out[i], { id = `{arg.kind}-{had + i}`, position = had + i - 1 })
			end
			local next_one = copy(again, { [arg.kind] = out, rest = copy(again.rest, { [arg.kind] = #out < 200 }) })
			next_one.more = nil
			B.search:set(next_one)
		end)
	end

	-- The end of a page, and an episode's words
	answers.more_shown = function()
		local page = B.page:peek()
		if page == nil or (B.more:peek() ~= nil and (B.more:peek() :: B.More).uri == page.uri) then
			return
		end
		B.more:set({ uri = page.uri, sections = {}, loading = true })
		later(600, function()
			local open = B.page:peek()
			if open == nil or open.uri ~= page.uri then
				return
			end
			local merch = section("merch", "Merch", "shelf", many(3, function(i: number)
				return card("link", "", ({ "Tour shirt", "Black vinyl, two records", "Enamel mug" })[i], ({ "€30", "€34", "€18" })[i], i + 17, { id = `m{i}`, url = "https://example.com/merch" })
			end))
			local sections = if page.kind == "artist"
				then {
					section("featuring", "Featuring", "shelf", many(6, function(i: number)
						return table.clone(MIXES[i])
					end)),
					section("concerts", "Concerts", "shelf", many(5, function(i: number)
						return concert(i, page.title)
					end), { more = `{page.uri}:concerts` }),
					merch,
				}
				elseif page.kind == "show" then { section("like", "More like this", "shelf", many(#SHOWS, show)) }
				else {
					section("by", `More by {page.owner or ""}`, "shelf", many(8, album)),
					section("like", "You might also like", "shelf", many(12, function(i: number)
						return album(i + 9)
					end)),
					merch,
				}
			B.more:set({ uri = page.uri, sections = sections, loading = false })
		end)
	end
	answers.unplayed = function(arg)
		B.page:set(copy(B.page:peek(), { unplayed = arg.on }))
	end
	answers.transcript_shown = function(arg)
		if not arg.on then
			B.transcript:set(nil)
			return
		end
		B.transcript:set({ uri = arg.uri, status = "loading", lines = {} })
		later(600, function()
			local lines: { any } = { { text = "Before the bridge", heading = true } }
			for i = 1, 140 do
				table.insert(lines, {
					ms = i * 9000,
					heading = false,
					text = ({
						"So you walk down to the water, and there it is.",
						"Half of it, I should say. The other half was never paid for, and nobody could agree on whose side was missing.",
						"My father ran the ferry. You can imagine what he thought of it.",
					})[i % 3 + 1],
				})
			end
			B.transcript:set({ uri = arg.uri, status = "ready", language = "en", lines = lines })
		end)
	end

	-- An album to come. An address that ends in "broken" fails the first time.
	function M.upcoming(uri: string)
		local again = B.upcoming:peek() ~= nil
		B.upcoming:set({ uri = uri, loading = true, songs = {} })
		later(700, function()
			local now = B.upcoming:peek()
			if now == nil or now.uri ~= uri then
				return
			elseif uri:find("broken$") and not again then
				B.upcoming:set({ uri = uri, loading = false, problem = "Spotify did not answer in time.", songs = {} })
				return
			end
			local songs: { any } = {}
			for i = 1, 9 do
				-- What came out ahead of it has its name already.
				songs[i] = if i % 4 == 1 then { name = `{FIRST[i]} {LAST[i + 2]}`, artists = ARTISTS[6] } else {}
			end
			B.upcoming:set({
				uri = uri,
				loading = false,
				name = `{FIRST[6]} {LAST[9]}`,
				artists = ARTISTS[6],
				artist_uri = "spotify:artist:demo6",
				image = data.cover(13),
				release = os.time() + 24 * DAY,
				songs = songs,
				saved = false,
			})
		end)
	end
	answers.pre_save = function(arg)
		B.upcoming:set(copy(B.upcoming:peek(), { saved = arg.on }))
	end
	answers.upcoming_close = function()
		B.upcoming:set(nil)
	end

	-- Concerts and tools
	towns("", false, {})
	answers.towns_search = function(arg)
		local find = arg.text:lower()
		if not find:find("%S") then
			towns(arg.text, false, {})
			return
		end
		towns(arg.text, true, {})
		later(400, function()
			if (B.towns:peek() :: B.Towns).text ~= arg.text then
				return
			end
			local out = {}
			for i, name in TOWNS do
				if name:lower():find(find, 1, true) then
					table.insert(out, { id = tostring(i), name = name })
				end
			end
			towns(arg.text, false, out)
		end)
	end
	answers.town_use = function(arg)
		town = TOWNS[tonumber(arg.id) or 1]
		towns("", false, {})
		answers.place_choose({ id = "radius", option = chosen["spotify:concerts#radius"] or "50" })
	end
	local checked: string? = nil
	local function check(read_now: number)
		local rows: { any }, seen: { [string]: boolean } = tools.rows() :: any, {}
		local twice: { any }, missing: { any } = {}, {}
		for i = 1, math.min(read_now, #rows) do
			local row = rows[i]
			-- Its names stand in for songs that are the same.
			if seen[row.name] then
				table.insert(twice, row)
			end
			seen[row.name] = true
			if row.playable == false then
				table.insert(missing, row)
			end
		end
		B.check:set({ uri = checked :: string, loading = read_now < #rows, read = math.min(read_now, #rows), total = #rows, twice = twice, missing = missing })
		if read_now < #rows then
			later(250, function()
				if checked then
					check(read_now + 100)
				end
			end)
		end
	end
	answers.check_shown = function(arg)
		local page = B.page:peek()
		checked = if arg.on and page then page.uri else nil
		if checked then
			check(0)
		else
			B.check:set(nil)
		end
	end
	local remove = answers.playlist_remove
	answers.playlist_remove = function(arg)
		remove(arg)
		if checked then
			check(math.huge)
		end
	end
end

M.moved = function(_uri: string) end
M.upcoming = function(_uri: string) end

return M
