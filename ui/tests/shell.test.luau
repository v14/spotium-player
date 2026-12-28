-- What stands around the page: the library, the top bar, Now Playing.

local function list(uri: string, name: string, changes: any?): any
	local out: any = { id = uri, uri = uri, name = name, owner = "Robin", mine = true, can_edit = true, depth = 0, folder = false }
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local LISTS = {
	list("spotify:playlist:a", "Morning"),
	list("folder:1", "Seasons", { folder = true }),
	list("spotify:playlist:b", "Winter", { depth = 1 }),
	list("spotify:playlist:c", "Attic", { owner = "Alex" }),
}

local function page(uri: string, title: string): any
	return {
		uri = uri,
		kind = "playlist",
		title = title,
		total = 0,
		duration_ms = 0,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	}
end

local function song(changes: any?): any
	local out: any = {
		uri = "spotify:track:1",
		context = "spotify:playlist:a",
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

local function waiting(id: string, name: string, queued: boolean?): any
	return { id = id, uri = `spotify:track:{id}`, name = name, artists = "Somebody", duration_ms = 61000, queued = queued == true }
end

local function open(w: number?): any
	local app: any = mount("test_entry.luau")
	app:resize(w or 1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", LISTS)
	app:set_state("page", page("spotify:playlist:a", "Morning"))
	app:frames(60)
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

type Box = { x: number, y: number, w: number, h: number }
local function box(app: any, on: string): Box
	local x, y, w, h = (app:tree(on) :: string):match(" (%-?%d+),(%-?%d+) (%d+)x(%d+)")
	return { x = tonumber(x) or -1, y = tonumber(y) or -1, w = tonumber(w) or -1, h = tonumber(h) or -1 }
end

test("the library lists Liked Songs first, and a folder folds", function()
	local app = open()
	expect(app:has("#liked")).to_be(true)
	expect(app:has('#playlists >> "Winter"')).to_be(true)
	app:click('#playlists >> "Seasons"')
	app:frames(30)
	expect(app:has('#playlists >> "Winter"')).to_be(false)
	app:click('#playlists >> "Seasons"')
	app:frames(30)
	expect(app:has('#playlists >> "Winter"')).to_be(true)
end)

test("searching the library finds what a folder holds", function()
	local app = open()
	app:type("#library-search", "wint")
	app:frames(30)
	expect(app:has('#playlists >> "Winter"')).to_be(true)
	expect(app:has('#playlists >> "Morning"')).to_be(false)
	app:click("#library-search-clear")
	app:frames(30)
	expect(app:has('#playlists >> "Morning"')).to_be(true)
end)

test("the library folds to covers and opens again", function()
	local app = open()
	expect(app:state("library-folded")).to_be(false)
	-- Its button comes up under the pointer.
	app:hover('#playlists >> "Morning"')
	app:frames(30)
	app:click("#fold-library")
	app:frames(60)
	expect(app:state("library-folded")).to_be(true)
	expect(app:tree("#fold-library")).to_contain("Open Your Library")
	app:click("#fold-library")
	app:frames(60)
	expect(app:state("library-folded")).to_be(false)
end)

test("back and forward go where the app says there is somewhere to go", function()
	local app = open()
	expect(app:tree("#back")).to_contain("disabled")
	app:set_state("nav", { back = true, forward = false, uri = "spotify:playlist:a" })
	app:frames(20)
	expect(app:tree("#back")).never.to_contain("disabled")
	expect(app:tree("#forward")).to_contain("disabled")
	app:click("#back")
	expect(sent(app, "go")[1].by).to_be(-1)
	app:set_state("nav", { back = false, forward = true, uri = "spotify:playlist:a" })
	app:frames(20)
	app:click("#forward")
	expect(sent(app, "go")[2].by).to_be(1)
end)

test("Home and Search are asked for, and show once the app is there", function()
	local app = open()
	app:click("#home")
	expect(sent(app, "open")[1].uri).to_be("spotify:home")
	app:set_state("nav", { back = true, forward = false, uri = "spotify:home" })
	app:set_state("page", nil)
	app:frames(60)
	expect(app:has("#home-page")).to_be(true)
	expect(#sent(app, "home_shown")).to_be(1)
	app:fill("#search", "attic")
	app:frames(60)
	expect(sent(app, "open")[2].uri).to_be("spotify:search")
end)

test("Tab stops at a search field once, and at no nameless link", function()
	local app = open()
	-- With nothing playing there is no nameless link either.
	expect(app:tree("#now-title")).to_contain("hidden")
	local full = page("spotify:playlist:a", "Morning")
	full.total = 1
	app:set_state("page", full)
	app:set_state("rows", { { id = "r1", position = 0, loaded = true, uri = "spotify:track:1", name = "Song 1", artists = "Somebody", duration_ms = 61000, playable = true, liked = false } })
	app:frames(30)
	app:click("#filter-box")
	app:frames(30)
	expect(app:tree("#filter")).to_contain("focused")
	app:key("shift+Tab")
	app:key("Tab")
	expect(app:tree("#filter")).to_contain("focused")
end)

test("Now Playing opens with the first song, shuts, and turns to the queue", function()
	local app = open()
	expect(app:has("#aside")).to_be(false)
	app:set_state("queue", { waiting("q1", "Song 2") })
	app:set_state("player", song())
	app:frames(60)
	expect(app:has("#now")).to_be(true)
	expect(app:has('#up-next >> "Song 2"')).to_be(true)
	app:click("#open-queue")
	app:frames(60)
	expect(app:has("#queue")).to_be(true)
	expect(app:has("#now")).to_be(false)
	app:click("#open-queue")
	app:frames(60)
	expect(app:has("#aside")).to_be(false)
end)

test("a small window starts with covers, and lays Now Playing over the page", function()
	local app = open(640)
	app:set_state("player", song())
	app:frames(60)
	expect(app:tree("#fold-library")).to_contain("Open Your Library")
	expect(app:has("#aside")).to_be(false)
	app:click("#player-more")
	app:frames(20)
	app:click('"Now Playing"')
	app:frames(60)
	expect(app:has("#now")).to_be(true)
	app:click("#close-aside")
	app:frames(60)
	expect(app:has("#aside")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("at 960 the library has its words, and one's own choice holds at any width", function()
	local app = open(960)
	expect(box(app, "#sidebar").w).to_be(272)
	app:resize(640, 820)
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(72)
	app:click("#fold-library")
	app:frames(60)
	expect(box(app, "#sidebar").w > 200).to_be(true)
	app:resize(960, 820)
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(272)
	app:command("fold-library")
	app:frames(60)
	app:resize(1440, 820)
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(72)
	expect(app:error()).to_be_nil()
end)

test("signing out forgets the way back", function()
	local app = open()
	app:click("#home")
	app:frames(30)
	app:set_state("session", { status = "signed_out" })
	app:frames(60)
	app:set_state("session", { status = "ready", name = "Alex" })
	app:frames(60)
	expect(app:has("#home-page")).to_be(false)
	expect(app:tree("#back")).to_contain("disabled")
end)

test("albums and artists are read when they are asked for", function()
	local app = open()
	expect(sent(app, "library_shown")[1].kind).to_be("albums")
	app:click("#library-kinds-on")
	app:frames(60)
	app:click("#kind-albums")
	app:frames(30)
	expect(app:has('#playlists >> "Loading"')).to_be(true)
	expect(app:has("#liked")).to_be(false)
	app:set_state("library", {
		albums = { { id = "x", uri = "spotify:album:x", kind = "album", title = "Blue Rooms", subtitle = "Album · Alex", round = false } },
	})
	app:frames(30)
	expect(app:has('#playlists >> "Loading"')).to_be(false)
	app:click('#playlists >> "Blue Rooms"')
	expect(sent(app, "open")[1].uri).to_be("spotify:album:x")
	app:click("#kind-clear")
	app:frames(30)
	expect(app:has("#liked")).to_be(true)
	app:click("#library-kinds-on")
	app:frames(60)
	app:click("#kind-artists")
	app:frames(30)
	expect(app:has('#playlists >> "Loading"')).to_be(true)
	app:set_state("library", { albums = {}, artists = {} })
	app:frames(30)
	expect(app:has('~"No artists yet"')).to_be(true)
	-- The chip that is on takes itself off.
	app:click("#kind-artists")
	app:frames(30)
	expect(app:has("#liked")).to_be(true)
	-- There are none, so nothing leads there.
	expect(app:has("#kind-artists")).to_be(false)
end)

test("a song of the queue has a heart in its menu once the app says how it stands", function()
	local app = open()
	local liked: any, unsaid = waiting("q1", "Song 2", true), waiting("n1", "Song 3")
	liked.liked = true
	app:set_state("queue", { liked, unsaid })
	app:set_state("player", song())
	app:frames(60)
	app:click("#open-queue")
	app:frames(60)
	app:right_click('#queue >> "Song 3, Somebody"')
	app:frames(20)
	expect(app:has('role:menuitem ~"Liked Songs"')).to_be(false)
	app:key("Escape")
	app:frames(30)
	app:right_click('#queue >> "Song 2, Somebody"')
	app:frames(20)
	app:click('"Remove from Liked Songs"')
	expect(sent(app, "like")).to_equal { { uri = liked.uri, on = false } }
end)

test("a song of the queue plays, and one's own can be taken out", function()
	local app = open()
	app:set_state("queue", { waiting("q1", "Song 2", true), waiting("n1", "Song 3") })
	app:set_state("player", song())
	app:frames(60)
	app:click("#open-queue")
	app:frames(60)
	app:double_click('#queue >> "Song 3, Somebody"')
	expect(sent(app, "queue_play")[1].id).to_be("n1")
	app:right_click('#queue >> "Song 2, Somebody"')
	app:frames(20)
	app:click('"Remove from queue"')
	expect(sent(app, "queue_remove")[1].id).to_be("q1")
	app:frames(30)
	-- It asks first, and Cancel leaves the queue as it was.
	app:click("#clear-queue")
	app:frames(30)
	app:click("#dialog-cancel")
	app:frames(30)
	expect(#sent(app, "queue_clear")).to_be(0)
	app:click("#clear-queue")
	app:frames(30)
	app:click("#clear-queue-yes")
	app:frames(30)
	expect(#sent(app, "queue_clear")).to_be(1)
	expect(app:error()).to_be_nil()
end)
