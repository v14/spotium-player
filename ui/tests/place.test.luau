-- The pages that aren't one of songs, what is added to Home and Search, the
-- end of a page, and the tools (docs/bridge/pages.md).

local function with(of: any, changes: any?): any
	for key, value in (changes or {}) :: any do
		of[key] = value
	end
	return of
end

local function card(kind: string, id: string, title: string, changes: any?): any
	return with({
		id = `{kind}-{id}`,
		uri = `spotify:{kind}:{id}`,
		kind = kind,
		title = title,
		subtitle = "Somebody",
		round = kind == "artist" or kind == "person",
	}, changes)
end

local function row(i: number, changes: any?): any
	return with({
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:track:{i}`,
		name = `Song {i}`,
		artists = "Somebody",
		artist_uri = "spotify:artist:one",
		album = "Record",
		album_uri = "spotify:album:one",
		duration_ms = 61000,
		playable = true,
		liked = false,
	}, changes)
end

local function rows(count: number): { any }
	local out = {}
	for i = 1, count do
		out[i] = row(i)
	end
	return out
end

local function section(id: string, title: string?, style: string, items: { any }, changes: any?): any
	return with({ id = id, title = title, style = style, items = items, rest = false, loading = false }, changes)
end

local function place(uri: string, kind: string, title: string, changes: any?): any
	return with({
		uri = uri,
		kind = kind,
		title = title,
		round = false,
		facts = {},
		links = {},
		pictures = {},
		choices = {},
		sections = {},
		loading = false,
		playable = false,
		saveable = false,
	}, changes)
end

local function open(uri: string?): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", {})
	app:set_state("nav", { back = false, forward = false, uri = uri or "spotify:home" })
	app:frames(60)
	return app
end

local function show(app: any, what: any)
	app:set_state("nav", { back = true, forward = false, uri = what.uri })
	app:set_state("place", what)
	app:frames(60)
end

local function at(what: any): any
	local app = open()
	show(app, what)
	return app
end

local function sent(app: any, name: string): { any }
	local out = {}
	for _, action in app:state("sent") do
		if action.name == name then
			table.insert(out, action.arg or true)
		end
	end
	return out
end

local KINDS = {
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
}

test("every kind of page opens, loads and scrolls to its end", function()
	local app: any = mount("test_places.luau")
	app:frames(80)
	for kind, uri in KINDS :: { [string]: string } do
		app:set_state("go-to", uri)
		app:frames(12)
		expect(app:state("place").kind).to_be(kind)
		expect(app:has("#place-title")).to_be(true)
		app:frames(70)
		expect(app:state("place").loading).to_be(false)
		expect(app:has("#place-loading")).to_be(false)
		expect(app:has("#place-empty")).to_be(false)
		for _ = 1, 12 do
			app:scroll("#place", 1500)
			app:frames(3)
		end
		expect(app:error()).to_be_nil()
	end
end)

test("a page on its way shows its title and skeletons", function()
	local app = at(place("spotify:whats-new", "whats_new", "What's New", { loading = true }))
	expect(app:has(`#place-title >> "What's New"`)).to_be(true)
	expect(app:has("#place-loading")).to_be(true)
end)

test("a page that failed is asked for again", function()
	local app = at(place("spotify:browse", "browse", "Browse all", { error = "Spotify did not answer." }))
	expect(app:has('"Spotify did not answer."')).to_be(true)
	app:click("#place-retry")
	expect(#sent(app, "place_retry")).to_be(1)
end)

test("a page with nothing in it says so and where to go", function()
	local app = at(place("spotify:whats-new", "whats_new", "What's New", { empty = "Nothing new from the artists and podcasts you follow" }))
	expect(app:has('"Nothing new from the artists and podcasts you follow"')).to_be(true)
	app:click("#place-go")
	expect(sent(app, "open")[1].uri).to_be("spotify:browse")
end)

test("a genre's tile and a shelf's Show all open their pages", function()
	local app = at(place("spotify:page:a", "genre", "Jazz", {
		color = "#8d67ab",
		sections = {
			section("moods", "Moods", "tiles", { card("page", "b", "Blues", { kind = "genre", color = "#477d95" }) }),
			section("new", "New albums", "shelf", { card("album", "one", "Record") }, { more = "spotify:section:x" }),
		},
	}))
	app:click('#place >> "Blues"')
	app:click('#place >> "Show all"')
	local opened = sent(app, "open")
	expect(opened[1].uri).to_be("spotify:page:b")
	expect(opened[2].uri).to_be("spotify:section:x")
	expect(app:error()).to_be_nil()
end)

test("a choice is sent once, and an order is a menu", function()
	local app = at(place("spotify:artist:a:discography", "discography", "Somebody", {
		choices = {
			{ id = "group", options = { { id = "all", label = "All" }, { id = "albums", label = "Albums" } }, selected = "all" },
			{ id = "order", label = "Sort by", options = { { id = "newest", label = "Newest first" }, { id = "name", label = "Name" } }, selected = "newest" },
		},
		sections = { section("releases", nil, "grid", { card("album", "one", "Record") }) },
	}))
	app:click("#choice-group-all")
	expect(#sent(app, "place_choose")).to_be(0)
	app:click("#choice-group-albums")
	app:click("#choice-order")
	app:frames(20)
	app:click('"Name"')
	local chosen = sent(app, "place_choose")
	expect(#chosen).to_be(2)
	expect(chosen[1].id).to_be("group")
	expect(chosen[1].option).to_be("albums")
	expect(chosen[2].id).to_be("order")
	expect(chosen[2].option).to_be("name")
end)

test("the rest of a list is asked for near its end, and not while it comes", function()
	local items = {}
	for i = 1, 40 do
		items[i] = card("concert", tostring(i), `Concert {i}`, { detail = "Fri 3 Jul 2026, 20:00" })
	end
	local what = place("spotify:venue:a", "venue", "Paradiso", { sections = { section("concerts", "Concerts", "list", items, { rest = true }) } })
	local app = at(what)
	expect(#sent(app, "place_more")).to_be(0)
	for _ = 1, 10 do
		app:scroll("#place", 1200)
		app:frames(12)
		if #sent(app, "place_more") > 0 then
			what.sections[1].loading = true
			app:set_state("place", what)
		end
	end
	expect(#sent(app, "place_more")).to_be(1)
	expect(sent(app, "place_more")[1].id).to_be("concerts")
end)

test("a radio plays from its button and from a song, has its own shuffle, and is kept once", function()
	local app = at(place("spotify:radio:track:a", "radio", "Song 1 Radio", {
		playable = true,
		saveable = true,
		sections = { section("songs", nil, "songs", {}, { rows = rows(50) }) },
	}))
	app:click("#place-play")
	app:set_state("shuffling", { place = { uri = "spotify:radio:track:a", mode = "off", smart = false } })
	app:frames(5)
	app:click("#place-shuffle")
	expect(sent(app, "shuffle_step")).to_equal { { uri = "spotify:radio:track:a" } }
	app:double_click('#place >> "Song 3"')
	local plays = sent(app, "place_play")
	expect(#plays).to_be(2)
	expect(plays[2].uri).to_be("spotify:track:3")
	app:click("#place-save")
	app:frames(2)
	app:click("#place-save")
	expect(#sent(app, "place_save")).to_be(1)
end)

test("several songs of a page are chosen and queued together", function()
	local app = at(place("spotify:radio:track:a", "radio", "Song 1 Radio", {
		playable = true,
		sections = { section("songs", nil, "songs", {}, { rows = rows(50) }) },
	}))
	app:click('#place >> "Song 2"')
	app:key("shift+ArrowDown")
	app:key("shift+ArrowDown")
	app:key("shift+Q")
	expect(#sent(app, "queue_add")[1].uris).to_be(3)
	expect(app:error()).to_be_nil()
end)

test("a song in a page that doesn't play as one plays alone", function()
	local app = at(place("spotify:recents", "recents", "Recently played", { sections = { section("today", "Today", "songs", {}, { rows = rows(4) }) } }))
	expect(app:has("#place-play")).to_be(false)
	app:double_click('#place >> "Song 2"')
	expect(sent(app, "play_song")[1].uri).to_be("spotify:track:2")
end)

test("a song's page plays it, likes it and leads to its credits", function()
	local app = at(place("spotify:track:7:page", "song", "Song 7", {
		subtitle = "Somebody",
		facts = { { label = "Plays", value = "1,234" } },
		sections = { section("song", nil, "songs", {}, { rows = { row(7) } }) },
	}))
	expect(app:has('#place >> "1,234"')).to_be(true)
	app:click("#place-play")
	expect(sent(app, "play_song")[1].uri).to_be("spotify:track:7")
	app:click("#place-like")
	expect(sent(app, "like")[1].on).to_be(true)
	app:click("#place-queue")
	expect(sent(app, "queue_add")[1].uri).to_be("spotify:track:7")
	app:click("#place-credits")
	expect(sent(app, "open")[1].uri).to_be("spotify:track:7:credits")
end)

test("an episode plays from a chapter and shows its words", function()
	local uri = "spotify:episode:7"
	local app = at(place(`{uri}:page`, "episode", "The bridge", {
		text = "About a bridge.",
		sections = { section("chapters", "Chapters", "list", { card("chapter", "2", "The flood", { uri = uri, seek_to = 90000 }) }) },
	}))
	app:click('#place >> "The flood"')
	local played = sent(app, "episode_play")
	expect(played[1].uri).to_be(uri)
	expect(played[1].ms).to_be(90000)
	app:click("#transcript-toggle")
	app:frames(4)
	expect(sent(app, "transcript_shown")[1].on).to_be(true)
	app:set_state("transcript", { uri = uri, status = "ready", lines = { { ms = 4000, text = "So you walk down.", heading = false } } })
	app:frames(20)
	app:click('"So you walk down."')
	expect(sent(app, "episode_play")[2].ms).to_be(4000)
	app:click("#transcript-toggle")
	app:frames(4)
	expect(sent(app, "transcript_shown")[2].on).to_be(false)
	expect(app:has("#transcript")).to_be(false)
end)

test("an episode's page opens what people say about it", function()
	local uri = "spotify:episode:7"
	local app = at(place(`{uri}:page`, "episode", "The bridge"))
	expect(app:has("#place-comments")).to_be(false)
	app:set_state("account", { folders = false, jam = false, prompted = false })
	app:frames(4)
	app:click("#place-comments")
	expect(sent(app, "comments_shown")[1].uri).to_be(uri)
	expect(app:error()).to_be_nil()
end)

test("somebody in the credits without a page can't be opened", function()
	local app = at(place("spotify:track:7:credits", "credits", "Credits", {
		subtitle = "Song 7",
		sections = { section("performers", "Performers", "list", { card("credit", "x", "Nobody", { uri = "" }), card("credit", "y", "Known", { uri = "spotify:artist:y" }) }) },
	}))
	app:click('#place >> "Nobody"')
	expect(#sent(app, "open")).to_be(0)
	app:click('#place >> "Known"')
	expect(sent(app, "open")[1].uri).to_be("spotify:artist:y")
end)

test("a ticket shop opens in the browser", function()
	local app = at(place("spotify:concert:a", "concert", "Somebody", {
		subtitle = "Fri 3 Jul 2026, 20:00",
		links = { { title = "Ticketshop", subtitle = "From €40", url = "https://example.com/tickets" } },
	}))
	app:click('#place >> "Ticketshop"')
	expect(sent(app, "open_link")[1].url).to_be("https://example.com/tickets")
end)

test("a town is found and used for concerts", function()
	local app = at(place("spotify:concerts", "concerts", "Concerts near you", { empty = "No concerts near here. Try another town or go further" }))
	app:click("#town")
	app:frames(20)
	app:fill("#town-field", "utr")
	app:frames(4)
	local asked = sent(app, "towns_search")
	expect(asked[#asked].text).to_be("utr")
	app:set_state("towns", { text = "utr", loading = false, items = { { id = "9", name = "Utrecht" } } })
	app:frames(20)
	app:click('"Utrecht"')
	expect(sent(app, "town_use")[1].id).to_be("9")
	app:set_state("towns", { text = "", loading = false, selected = "Utrecht", items = {} })
	app:frames(20)
	expect(app:has('#town >> "Utrecht"')).to_be(true)
end)

test("the listening stats are numbers and say what is counted", function()
	local app = at(place("spotify:stats", "stats", "Your listening", {
		text = "Counts what you play in Spotium on this computer.",
		facts = { { label = "Songs played", value = "412" }, { label = "Days in a row", value = "9" } },
		sections = { section("songs", "Top songs", "songs", {}, { rows = { row(1, { plays = 64 }) } }) },
	}))
	expect(app:has('#facts >> "412"')).to_be(true)
	expect(app:has('#stats-since')).to_be(true)
	expect(app:has('#place >> "64"')).to_be(true)
end)

test("a page comes back where it was left", function()
	local items = {}
	for i = 1, 30 do
		items[i] = card("episode", tostring(i), `Episode {i}`)
	end
	local what = place("spotify:episodes", "episodes", "Your Episodes", { sections = { section("all", nil, "list", items) } })
	local app = at(what)
	app:scroll("#place", 600)
	app:frames(30)
	expect(app:has("#place-bar")).to_be(true)
	app:click('#place >> "Episode 12"')
	expect(sent(app, "open")[1].uri).to_be("spotify:episode:12:page")
	expect(app:error()).to_be_nil()
end)

test("a pasted link opens, and words are searched for", function()
	local app = open()
	app:fill("#search", "https://open.spotify.com/album/abc?si=1")
	app:frames(10)
	expect(sent(app, "open_link")[1].url).to_be("https://open.spotify.com/album/abc?si=1")
	app:wait("#never", { timeout_ms = 500 })
	expect(#sent(app, "search")).to_be(0)
	expect(app:tree("#search")).never.to_contain("open.spotify")
end)

test("one kind of a search goes on past its first results", function()
	local app = open("spotify:search")
	local albums = {}
	for i = 1, 60 do
		albums[i] = card("album", tostring(i), `Record {i}`)
	end
	app:fill("#search", "rec")
	app:wait("#never", { timeout_ms = 500 })
	app:set_state("search", {
		text = "rec",
		loading = false,
		songs = {},
		artists = {},
		albums = albums,
		playlists = {},
		shows = {},
		episodes = {},
		rest = { albums = true },
	})
	app:frames(40)
	app:click('#search-page >> "Show all"')
	app:frames(30)
	expect(app:has("#found-albums")).to_be(false)
	for _ = 1, 10 do
		app:scroll("#search-page", 1500)
		app:frames(12)
	end
	expect(sent(app, "search_more")[1].kind).to_be("albums")
end)

test("recent searches are opened, forgotten and cleared", function()
	local app = open("spotify:search")
	app:set_state("searches", { card("artist", "a", "Low Harbour"), card("album", "b", "Record") })
	app:frames(30)
	app:click('#searches >> "Record"')
	expect(sent(app, "open")[1].uri).to_be("spotify:album:b")
	app:click('#searches >> "Remove Low Harbour"')
	expect(sent(app, "search_forget")[1].uri).to_be("spotify:artist:a")
	app:click("#searches-clear")
	expect(#sent(app, "searches_clear")).to_be(1)
end)

test("Home narrows to podcasts and opens a whole shelf", function()
	local app = open()
	app:set_state("home", {
		greeting = "Good evening",
		recent = {},
		shelves = { { id = "new", title = "New releases", items = { card("album", "one", "Record") }, more = "spotify:home:new" } },
		loading = false,
		filters = { { id = "all", label = "All" }, { id = "podcasts", label = "Podcasts" } },
		filter = "all",
	})
	app:frames(60)
	app:click("#home-podcasts")
	expect(sent(app, "home_filter")[1].id).to_be("podcasts")
	app:click('#home-page >> "Show all"')
	expect(sent(app, "open")[1].uri).to_be("spotify:home:new")
	app:click("#entry-whats-new")
	expect(sent(app, "open")[2].uri).to_be("spotify:whats-new")
	app:click("#entry-more")
	app:frames(20)
	app:click('"Your listening"')
	expect(sent(app, "open")[3].uri).to_be("spotify:stats")
end)

local function page(kind: string, changes: any?): any
	return with({
		uri = `spotify:{kind}:one`,
		kind = kind,
		title = "It",
		total = 0,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	}, changes)
end

local function show_page(app: any, what: any, songs: { any })
	what.total = #songs
	app:set_state("nav", { back = true, forward = false, uri = what.uri })
	app:set_state("place", nil)
	app:set_state("page", what)
	app:set_state("rows", songs)
	app:frames(60)
end

test("an album ends with albums like it, asked for once", function()
	local app = open()
	show_page(app, page("album"), rows(3))
	expect(#sent(app, "more_shown")).to_be(1)
	app:set_state("more", { uri = "spotify:album:one", loading = false, sections = { section("like", "You might also like", "shelf", { card("album", "two", "Other") }) } })
	app:frames(40)
	app:scroll("#page", 900)
	app:frames(20)
	app:click('#page-end >> "Other"')
	expect(sent(app, "open")[1].uri).to_be("spotify:album:two")
	expect(#sent(app, "more_shown")).to_be(1)
end)

test("an artist's page leads to the discography", function()
	local app = open()
	show_page(app, page("artist"), rows(3))
	app:scroll("#page", 900)
	app:frames(20)
	app:click("#artist-discography")
	expect(sent(app, "open")[1].uri).to_be("spotify:artist:one:discography")
end)

test("a podcast shows how far one is and only what is unplayed", function()
	local app = open()
	show_page(app, page("show", { unplayed = false }), { row(1, { uri = "spotify:episode:1", progress_ms = 30000 }), row(2, { uri = "spotify:episode:2", finished = true }) })
	expect(app:tree("#page")).to_contain("1 min left")
	-- Marked as finished, it is that at once.
	app:set_state("account", { folders = false, jam = false, prompted = false, finished = { "spotify:episode:1" } })
	app:frames(4)
	expect(app:tree("#page")).never.to_contain("1 min left")
	app:click("#unplayed")
	expect(sent(app, "unplayed")[1].on).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("copies in a playlist are found and taken out one by one", function()
	local app = open()
	show_page(app, page("playlist", { mine = true, can_edit = true }), rows(4))
	app:click("#more")
	app:frames(20)
	app:click('"Find duplicates"')
	app:frames(20)
	expect(sent(app, "check_shown")[1].on).to_be(true)
	app:set_state("check", { uri = "spotify:playlist:one", loading = false, read = 4, total = 4, twice = { row(4, { name = "Song 1" }) }, missing = {} })
	app:frames(20)
	app:click("#check-remove-r4")
	expect(sent(app, "playlist_remove")[1].id).to_be("r4")
	app:set_state("check", { uri = "spotify:playlist:one", loading = false, read = 3, total = 3, twice = {}, missing = {} })
	app:frames(20)
	expect(app:has("#check-clean")).to_be(true)
	app:click("#check-done")
	app:frames(30)
	expect(sent(app, "check_shown")[2].on).to_be(false)
	expect(app:tree("#check")).to_contain("hidden")
end)

test("the keyboard reaches a page's buttons and cards", function()
	local app = at(place("spotify:browse", "browse", "Browse all", { sections = { section("all", nil, "tiles", { card("page", "b", "Blues", { kind = "genre" }) }) } }))
	for _ = 1, 40 do
		app:key("Tab")
		app:key("Enter")
		app:frames(1)
		local opened = sent(app, "open")
		if #opened > 0 and opened[#opened].uri == "spotify:page:b" then
			return
		end
	end
	expect("the tile").to_be("reached by Tab")
end)

test("all copies in a playlist are taken out with one action", function()
	local app = open("spotify:playlist:one")
	app:set_state("page", { uri = "spotify:playlist:one", kind = "playlist", title = "Mine", total = 5, loading = false, filter = "", sort = "custom", descending = false, can_edit = true, mine = true })
	app:frames(60)
	app:click("#more")
	app:frames(20)
	app:click('"Find duplicates"')
	app:set_state("check", { uri = "spotify:playlist:one", loading = true, read = 4, total = 5, twice = { row(4) }, missing = {} })
	app:frames(40)
	expect(app:has("#check-remove-all")).to_be(false)
	app:set_state("check", { uri = "spotify:playlist:one", loading = false, read = 5, total = 5, twice = { row(4), row(5) }, missing = { row(2) } })
	app:frames(20)
	app:click("#check-remove-all")
	local removed = sent(app, "playlist_remove")
	expect(#removed).to_be(1)
	expect(table.concat(removed[1].ids, " ")).to_be("r4 r5")
	app:set_state("check", { uri = "spotify:playlist:one", loading = false, read = 3, total = 3, twice = {}, missing = { row(2) } })
	app:frames(30)
	expect(app:has("#check-remove-all")).to_be(false)
	expect(app:error()).to_be_nil()
end)

local SOON = "spotify:prerelease:soon"

local function album(changes: any?): any
	return with({
		uri = SOON,
		loading = false,
		name = "Late Rivers",
		artists = "Somebody",
		artist_uri = "spotify:artist:one",
		release = os.time() + 86400,
		songs = { { name = "First light", artists = "Somebody" }, {} },
		saved = false,
	}, changes)
end

test("an album to come loads, and is pre-saved once a press", function()
	local app = open()
	app:set_state("upcoming", { uri = SOON, loading = true, songs = {} })
	app:frames(40)
	expect(app:has("#upcoming-loading")).to_be(true)
	expect(app:has("#pre-save")).to_be(false)
	-- Spotify has not said whether it is saved.
	local unsaid = album()
	unsaid.saved = nil
	app:set_state("upcoming", unsaid)
	app:frames(40)
	expect(app:has("#upcoming-loading")).to_be(false)
	expect(app:has('#upcoming >> "Late Rivers"')).to_be(true)
	expect(app:has('#upcoming >> "Out tomorrow · 2 songs"')).to_be(true)
	expect(app:has('#upcoming >> "First light"')).to_be(true)
	expect(app:has('#upcoming >> "Name not known yet"')).to_be(true)
	expect(app:has("#pre-save")).to_be(false)
	app:set_state("upcoming", album())
	app:frames(10)
	app:click("#pre-save")
	expect(#sent(app, "pre_save")).to_be(1)
	expect(sent(app, "pre_save")[1].uri).to_be(SOON)
	expect(sent(app, "pre_save")[1].on).to_be(true)
	app:set_state("upcoming", album({ saved = true }))
	app:frames(10)
	expect(app:has('#pre-save >> "Pre-saved"')).to_be(true)
	app:click("#pre-save")
	expect(sent(app, "pre_save")[2].on).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("an album to come closes once, and not when its page opened instead", function()
	local app = open()
	app:set_state("upcoming", album({ songs = { {}, {} } }))
	app:frames(40)
	-- No list of songs nobody knows yet.
	expect(app:has("#upcoming-songs")).to_be(false)
	app:click("#upcoming-close")
	expect(#sent(app, "upcoming_close")).to_be(1)
	app:set_state("upcoming", nil)
	app:frames(60)
	expect(#sent(app, "upcoming_close")).to_be(1)
	app:set_state("upcoming", album())
	app:frames(40)
	app:click("#upcoming-artist")
	expect(#sent(app, "upcoming_close")).to_be(2)
	expect(sent(app, "open")[1].uri).to_be("spotify:artist:one")
	app:set_state("upcoming", nil)
	app:frames(60)
	expect(#sent(app, "upcoming_close")).to_be(2)
	expect(app:error()).to_be_nil()
end)

test("an album to come that failed is asked for again", function()
	local app = open()
	app:set_state("upcoming", { uri = SOON, loading = false, problem = "Spotify did not answer.", songs = {} })
	app:frames(40)
	expect(app:has('"Spotify did not answer."')).to_be(true)
	expect(app:has("#pre-save")).to_be(false)
	app:click("#upcoming-retry")
	expect(sent(app, "open")[1].uri).to_be(SOON)
end)

test("the demo opens an album to come over the page", function()
	local app: any = mount("test_places.luau")
	app:frames(80)
	app:set_state("go-to", SOON)
	app:frames(80)
	expect(app:has("#pre-save")).to_be(true)
	app:click("#pre-save")
	app:frames(5)
	expect(app:has('"Pre-saved"')).to_be(true)
	app:click("#upcoming-close")
	app:frames(60)
	expect(app:state("upcoming")).to_be_nil()
	expect(app:state("nav").uri).to_be("spotify:home")
	expect(app:error()).to_be_nil()
end)
