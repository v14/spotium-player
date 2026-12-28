-- Home, Search, the detail pages, lyrics, devices, friends and playlists.

local function card(kind: string, id: string, title: string, changes: any?): any
	local out: any = {
		id = `{kind}-{id}`,
		uri = `spotify:{kind}:{id}`,
		kind = kind,
		title = title,
		subtitle = "Somebody",
		round = kind == "artist",
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function row(i: number, changes: any?): any
	local out: any = {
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
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function song(changes: any?): any
	local out: any = {
		uri = "spotify:track:1",
		name = "Song 1",
		artists = "Somebody",
		duration_ms = 61000,
		playing = true,
		waiting = false,
		shuffling = "off", smart = false,
		["repeat"] = "off",
		liked = false,
		volume = 0.5,
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function page(kind: string, title: string, changes: any?): any
	local out: any = {
		uri = `spotify:{kind}:one`,
		kind = kind,
		title = title,
		total = 0,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function open(uri: string?): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", {
		{ id = "a", uri = "spotify:playlist:a", name = "Morning", owner = "Robin", mine = true, can_edit = true, depth = 0, folder = false },
		{ id = "b", uri = "spotify:playlist:b", name = "Attic", owner = "Alex", mine = false, can_edit = false, depth = 0, folder = false },
	})
	app:set_state("nav", { back = false, forward = false, uri = uri or "spotify:home" })
	app:frames(60)
	return app
end

local function show(app: any, what: any, rows: { any })
	what.total = #rows
	app:set_state("nav", { back = true, forward = false, uri = what.uri })
	app:set_state("page", what)
	app:set_state("rows", rows)
	app:frames(60)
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

test("Home shows what was played and its shelves, and opens a card", function()
	local app = open()
	expect(app:has("#home-page")).to_be(true)
	app:set_state("home", {
		greeting = "Good evening",
		recent = { card("playlist", "a", "Morning") },
		shelves = { { id = "new", title = "New releases", items = { card("album", "one", "Record"), card("album", "two", "Other") } } },
		loading = false,
	})
	app:frames(60)
	expect(app:has('"Good evening"')).to_be(true)
	expect(app:has('"New releases"')).to_be(true)
	app:click('#home-page >> "Other"')
	expect(sent(app, "open")[1].uri).to_be("spotify:album:two")
	expect(app:error()).to_be_nil()
end)

test("a Home that failed says so and is asked for again", function()
	local app = open()
	app:set_state("home", { greeting = "", recent = {}, shelves = {}, loading = false, error = "Spotify did not answer." })
	app:frames(60)
	expect(app:has('"Spotify did not answer."')).to_be(true)
	local before = #sent(app, "home_shown")
	app:click('#home-page >> "Try again"')
	expect(#sent(app, "home_shown")).to_be(before + 1)
end)

test("a search is sent once the typing rests, and its pills are what it found", function()
	local app = open("spotify:search")
	app:fill("#search", "win")
	app:wait("#never", { timeout_ms = 600 })
	app:frames(40)
	local asked = sent(app, "search")
	expect(asked[#asked].text).to_be("win")
	app:set_state("search", {
		text = "win",
		loading = false,
		top = card("artist", "one", "Winona"),
		songs = { row(1), row(2) },
		artists = { card("artist", "one", "Winona") },
		albums = {},
		playlists = {},
		shows = {},
		episodes = {},
	})
	app:frames(60)
	expect(app:has("#top-result")).to_be(true)
	expect(app:tree("#found-pill-artists")).never.to_contain("hidden")
	expect(app:tree("#found-pill-albums")).to_contain("hidden")
	app:click("#found-pill-songs")
	app:frames(40)
	expect(app:has("#top-result")).to_be(false)
	app:double_click('#search-page >> "Song 2"')
	expect(sent(app, "play_song")[1].uri).to_be("spotify:track:2")
	expect(app:error()).to_be_nil()
end)

test("an album has its discs, and an artist can be followed", function()
	local app = open()
	show(app, page("album", "Record"), { row(1, { disc = 1 }), row(2, { disc = 2 }) })
	expect(app:has('"Disc 1"')).to_be(true)
	expect(app:has('"Disc 2"')).to_be(true)
	show(app, page("artist", "Winona"), { row(1), row(2) })
	app:set_state("artist", {
		uri = "spotify:artist:one",
		following = false,
		listeners = 1200,
		releases = { { id = "albums", title = "Albums", items = { card("album", "one", "Record") } } },
		related = {},
	})
	app:frames(60)
	expect(app:has('"Albums"')).to_be(true)
	expect(app:has('"Fans also like"')).to_be(false)
	app:click("#follow")
	expect(sent(app, "follow")[1].uri).to_be("spotify:artist:one")
	expect(sent(app, "follow")[1].on).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a page one comes back to stands where it was left", function()
	local app = open()
	local many = {}
	for i = 1, 200 do
		many[i] = row(i)
	end
	show(app, page("playlist", "Long"), many)
	app:scroll("#page", 3000)
	app:frames(60)
	expect(app:has('"Song 50"')).to_be(true)
	app:set_state("nav", { back = false, forward = true, uri = "spotify:home" })
	app:set_state("page", nil)
	app:set_state("rows", {})
	app:frames(60)
	app:click("#forward")
	show(app, page("playlist", "Long", { loading = true }), {})
	show(app, page("playlist", "Long"), many)
	app:frames(30)
	expect(app:has('"Song 50"')).to_be(true)
	expect(app:has('"Song 1"')).to_be(false)
end)

test("lyrics are read while they show, and a line goes to its place", function()
	local app = open()
	app:set_state("player", song())
	app:frames(60)
	expect(#sent(app, "lyrics_shown")).to_be(0)
	app:click("#open-lyrics")
	app:frames(40)
	expect(sent(app, "lyrics_shown")[1].on).to_be(true)
	app:set_state("lyrics", {
		uri = "spotify:track:1",
		status = "ready",
		synced = true,
		lines = { { ms = 0, text = "First words" }, { ms = 9000, text = "" }, { ms = 20000, text = "Last words" } },
	})
	app:frames(60)
	app:click('#lyrics >> "Last words"')
	expect(sent(app, "seek")[1].ms).to_be(20000)
	app:set_state("lyrics", { uri = "spotify:track:1", status = "none", synced = false, lines = {} })
	app:frames(60)
	expect(app:has("#no-lyrics")).to_be(true)
	app:key("Escape")
	app:frames(60)
	expect(app:has("#lyrics")).to_be(false)
	expect(sent(app, "lyrics_shown")[2].on).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("another device can be chosen, and is named while it plays", function()
	local app = open()
	app:set_state("player", song())
	app:set_state("devices", {
		{ id = "here", name = "This Mac", kind = "computer", active = true, here = true },
		{ id = "k", name = "Kitchen", kind = "speaker", active = false, here = false },
	})
	app:frames(60)
	app:click("#open-devices")
	app:frames(40)
	expect(sent(app, "devices_shown")[1].on).to_be(true)
	app:click("#device-k")
	expect(sent(app, "use_device")[1].id).to_be("k")
	app:set_state("player", song({ device = "Kitchen" }))
	app:set_state("devices", {
		{ id = "here", name = "This Mac", kind = "computer", active = false, here = true },
		{ id = "k", name = "Kitchen", kind = "speaker", active = true, here = false },
	})
	app:frames(60)
	expect(app:has('~"Listening on Kitchen"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("friends have a button only when there is something of them", function()
	local app = open()
	expect(app:has("#open-friends")).to_be(false)
	app:set_state("friends", {
		{ id = "ana", name = "Ana", song = "Song 9", artists = "Somebody", uri = "spotify:track:9", playing = false, context = "spotify:playlist:far", context_name = "Faraway", at = (os.time() - 7200) * 1000 },
	})
	app:frames(60)
	app:click("#open-friends")
	app:frames(60)
	expect(app:has('#friends >> ~"Song 9"')).to_be(true)
	expect(app:has('#friends >> "2 hr"')).to_be(true)
	expect(app:has('#friends >> "Faraway"')).to_be(true)
	expect(#sent(app, "friends_shown")).to_be(1)
	expect(sent(app, "friends_shown")[1].on).to_be(true)
	app:set_state("friends", nil)
	app:frames(60)
	expect(app:has("#friends")).to_be(false)
	expect(sent(app, "friends_shown")[2].on).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("a playlist is made with a name, and not without one", function()
	local app = open()
	app:click("#new-playlist")
	app:frames(40)
	expect(app:tree("#dialog-save")).to_contain("disabled")
	app:type("#playlist-name", "  Rainy days ")
	app:frames(10)
	app:click("#dialog-save")
	app:frames(40)
	expect(sent(app, "playlist_new")[1].name).to_be("Rainy days")
	expect(app:tree("#playlist-name")).to_contain("hidden")
	expect(app:error()).to_be_nil()
end)

test("a playlist is deleted only once that is confirmed, and only one's own", function()
	local app = open()
	app:right_click('#playlists >> "Attic"')
	app:frames(20)
	expect(app:has('"Delete"')).to_be(false)
	app:key("Escape")
	app:frames(30)
	app:right_click('#playlists >> "Morning"')
	app:frames(20)
	app:click('"Delete"')
	app:frames(40)
	expect(#sent(app, "playlist_delete")).to_be(0)
	app:click("#dialog-cancel")
	app:frames(40)
	expect(#sent(app, "playlist_delete")).to_be(0)
	app:right_click('#playlists >> "Morning"')
	app:frames(20)
	app:click('"Delete"')
	app:frames(40)
	app:click("#dialog-delete")
	expect(sent(app, "playlist_delete")[1].uri).to_be("spotify:playlist:a")
	expect(app:error()).to_be_nil()
end)

test("only what one can edit has its songs moved and removed", function()
	local app = open()
	local rows = { row(1), row(2), row(3) }
	show(app, page("playlist", "Mine", { can_edit = true }), rows)
	app:right_click('#songs >> "Song 2"')
	app:frames(20)
	app:click('"Remove from this playlist"')
	expect(sent(app, "playlist_remove")[1].id).to_be("r2")
	app:frames(30)
	app:drag('#songs >> "Song 1"', '#songs >> "Song 3"')
	app:frames(30)
	expect(sent(app, "playlist_move")[1].ids).to_equal { "r1" }
	show(app, page("playlist", "Theirs", { uri = "spotify:playlist:two", can_edit = false }), rows)
	app:drag('#songs >> "Song 1"', '#songs >> "Song 3"')
	app:frames(30)
	expect(#sent(app, "playlist_move")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("a shared playlist takes changes to its songs, and is not deleted", function()
	local app = open()
	local shared = page("playlist", "Shared", { can_edit = true, mine = false, saved = true })
	show(app, shared, { row(1), row(2) })
	app:click("#page-title")
	app:frames(30)
	expect(#sent(app, "playlist_edit")).to_be(0)
	expect(app:has('"Edit details"')).to_be(false)
	expect(app:has('"Delete"')).to_be(false)
	app:right_click('#songs >> "Song 1"')
	app:frames(20)
	expect(app:has('"Remove from this playlist"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a library list that failed can be tried again", function()
	local app = open()
	app:click("#library-kinds-on")
	app:frames(60)
	app:click("#kind-albums")
	app:set_state("library", { failed = { albums = true } })
	app:frames(60)
	local before = #sent(app, "library_shown")
	app:click("#library-again")
	expect(sent(app, "library_shown")[before + 1].kind).to_be("albums")
	expect(app:error()).to_be_nil()
end)

-- Whatever the app gives as its picture and its colour, Liked Songs has the
-- heart it has in the library.
test("Liked Songs has one picture wherever it shows", function()
	local app = open()
	local liked: any = card("liked", "x", "Liked Songs")
	liked.uri = "spotify:collection"
	liked.image = nil
	expect(app:has("#sidebar >> .liked-cover")).to_be(true)
	app:set_state("home", {
		greeting = "Hello",
		recent = { liked, card("playlist", "a", "Morning") },
		shelves = { { id = "back", title = "Jump back in", items = { liked, card("album", "one", "Record") } } },
		loading = false,
	})
	app:frames(60)
	expect(app:has('#home-page >> role:button "Liked Songs" >> .liked-cover')).to_be(true)
	expect(app:has('#home-page >> role:button "Morning" >> .liked-cover')).to_be(false)

	local rows = { row(1), row(2) }
	show(app, page("liked", "Liked Songs", { uri = "spotify:collection", color = nil }), rows)
	expect(app:has("#page >> .liked-cover")).to_be(true)
	-- The page is tinted with its colour, though the app names none.
	expect(app:has("#head-colour")).to_be(true)
	show(app, page("playlist", "Morning"), rows)
	expect(app:has("#page >> .liked-cover")).to_be(false)
	expect(app:has("#head-colour")).to_be(false)

	app:set_state("nav", { back = true, forward = false, uri = "spotify:search" })
	app:frames(40)
	app:fill("#search", "liked")
	app:wait("#never", { timeout_ms = 600 })
	app:set_state("search", {
		text = "liked",
		loading = false,
		top = liked,
		songs = {},
		artists = {},
		albums = {},
		playlists = { liked },
		shows = {},
		episodes = {},
	})
	app:frames(60)
	expect(app:has("#top-result >> .liked-cover")).to_be(true)
	expect(app:error()).to_be_nil()
end)
