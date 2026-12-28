-- The library beside the page: its pins and orders, folders, the chips over
-- it and what its rows say.

local function list(id: string, name: string, changes: any?): any
	local out: any = { id = id, uri = `spotify:playlist:{id}`, name = name, owner = "Robin", mine = true, can_edit = true, depth = 0, folder = false }
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function folder(id: string, name: string, depth: number?): any
	return { id = `folder:{id}`, uri = "", name = name, mine = false, can_edit = false, depth = depth or 0, folder = true }
end

local function card(kind: string, id: string, title: string, changes: any?): any
	local out: any = { id = id, uri = `spotify:{kind}:{id}`, kind = kind, title = title, subtitle = if kind == "artist" then "Artist" else "Album · The Ferries", round = kind == "artist" }
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local ACCOUNT = { pins = {}, hidden_artists = {}, left_out = {}, finished = {}, folders = true }

local function open(playlists: { any }, pins: { string }?, library: any?): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", playlists)
	local account = table.clone(ACCOUNT)
	account.pins = pins or {} :: any
	app:set_state("account", account)
	if library then
		app:set_state("library", library)
	end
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

type Box = { name: string, x: number, y: number, w: number, h: number }

-- The words under `on`, top to bottom, that are one of `names`.
local function words(app: any, on: string, names: { string }): { Box }
	local out: { Box } = {}
	for name, x, y, w, h in app:tree(on):gmatch('"([^"\n]*)" (%-?%d+),(%-?%d+) (%d+)x(%d+)') do
		if table.find(names, name) and not (out[#out] and out[#out].name == name) then
			table.insert(out, { name = name, x = tonumber(x) :: number, y = tonumber(y) :: number, w = tonumber(w) :: number, h = tonumber(h) :: number })
		end
	end
	return out
end

local function order(app: any, names: { string }): { string }
	local seen, out = {}, {}
	for _, one in words(app, "#playlists", names) do
		if not seen[one.name] then
			seen[one.name] = true
			table.insert(out, one.name)
		end
	end
	return out
end

-- Where a row's name starts.
local function left(app: any, name: string): number
	-- Its second line starts where the first does.
	local tree: string = app:tree("#playlists")
	local at = tree:match(`button "{name}" [^\n]*\n.-text "[^"]*" (%-?%d+),`)
	return tonumber(at) or -1
end

local FOUR = { "Liked Songs", "Harbour", "Lanterns", "Tides" }

test("four pins stand in the order they were pinned in, whatever the order of the rest", function()
	local playlists = { list("t", "Tides", { added = 90 }), list("n", "Newest", { added = 99 }), list("l", "Lanterns", { added = 50 }), list("h", "Harbour", { added = 10 }) }
	local pins = { "spotify:collection", "spotify:playlist:h", "spotify:playlist:l", "spotify:playlist:t" }
	local app = open(playlists, pins)
	local all = { "Liked Songs", "Harbour", "Lanterns", "Tides", "Newest" }
	expect(order(app, all)).to_equal(all)
	for _, by in { "name", "added", "owner", "custom" } do
		app:set_state("library-orders", { all = by, playlists = by })
		app:frames(20)
		expect(order(app, all)).to_equal(all)
	end
	app:click("#kind-playlists")
	app:frames(20)
	expect(order(app, all)).to_equal(all)
	-- One more goes under them.
	local account = table.clone(ACCOUNT)
	account.pins = { pins[1], pins[2], pins[3], "spotify:playlist:n" } :: any
	app:set_state("account", account)
	app:frames(20)
	expect(order(app, all)).to_equal { "Liked Songs", "Harbour", "Lanterns", "Newest", "Tides" }
	expect(order(app, FOUR)[1]).to_be("Liked Songs")
	expect(app:error()).to_be_nil()
end)

test("everything stands in one list, what was opened or added last first", function()
	local app = open(
		{ list("a", "Harbour", { added = 10, played = 80 }), folder("f", "Seasons"), list("b", "Winter", { depth = 1, added = 60 }), list("c", "Tides", { added = 20 }) },
		nil,
		{ albums = { card("album", "x", "Blue Rooms", { added = 70 }) }, artists = { card("artist", "y", "The Ferries", { added = 5, played = 90 }) }, shows = {} }
	)
	local names = { "Liked Songs", "The Ferries", "Harbour", "Blue Rooms", "Seasons", "Winter", "Tides" }
	expect(app:tree("#library-sort")).to_contain("Recents")
	expect(order(app, names)).to_equal(names)
	app:click("#library-sort")
	app:frames(30)
	-- An order made by hand is the playlists' alone.
	expect(app:has('"Custom order"')).to_be(false)
	app:click('"Alphabetical"')
	app:frames(30)
	expect(order(app, names)).to_equal { "Liked Songs", "Blue Rooms", "Harbour", "Seasons", "Winter", "The Ferries", "Tides" }
	-- Each part keeps its own.
	app:click("#kind-playlists")
	app:frames(30)
	expect(app:tree("#library-sort")).to_contain("Recents")
	app:click("#library-sort")
	app:frames(30)
	app:click('"Custom order"')
	app:frames(30)
	expect(order(app, names)).to_equal { "Liked Songs", "Harbour", "Seasons", "Winter", "Tides" }
	app:click("#kind-clear")
	app:frames(30)
	expect(app:tree("#library-sort")).to_contain("Alphabetical")
	expect(app:error()).to_be_nil()
end)

test("an order chosen again runs the other way, for its part alone", function()
	-- One without a time, and a folder within another.
	local app = open {
		list("a", "Harbour", { added = 20 }),
		folder("s", "Seasons"),
		list("w", "Winter", { depth = 1, added = 30 }),
		folder("c", "Coast", 1),
		list("n", "Snow", { depth = 2 }),
		list("t", "Tides", { added = 40 }),
	}
	app:set_state("library-orders", { all = "custom", playlists = "custom" })
	app:frames(20)
	local ALL = { "Liked Songs", "Harbour", "Seasons", "Winter", "Coast", "Snow", "Tides" }
	local function choose(what: string)
		app:click("#library-sort")
		app:frames(30)
		app:click(`role:menuitem "{what}"`)
		app:frames(30)
	end
	choose("Alphabetical")
	expect(order(app, ALL)).to_equal { "Liked Songs", "Harbour", "Seasons", "Coast", "Snow", "Winter", "Tides" }
	choose("Alphabetical")
	expect(order(app, ALL)).to_equal { "Liked Songs", "Tides", "Seasons", "Winter", "Coast", "Snow", "Harbour" }
	-- Another starts at its own beginning, and what has no time stays last.
	choose("Recently added")
	expect(order(app, ALL)).to_equal { "Liked Songs", "Tides", "Seasons", "Winter", "Coast", "Snow", "Harbour" }
	choose("Recently added")
	expect(order(app, ALL)).to_equal { "Liked Songs", "Harbour", "Seasons", "Winter", "Coast", "Snow", "Tides" }
	app:click("#kind-playlists")
	app:frames(30)
	-- One made by hand has one way.
	choose("Custom order")
	choose("Custom order")
	expect(order(app, ALL)).to_equal { "Liked Songs", "Harbour", "Seasons", "Winter", "Coast", "Snow", "Tides" }
	expect(app:state("library-orders-turned")).to_equal { all = true }
	expect(app:error()).to_be_nil()
end)

test("rows stand as far in as they lie deep, also when that is known only later", function()
	local names = { "Harbour", "Seasons", "Winter", "Coast", "Snow", "Tides" }
	local flat = {}
	for i, name in names do
		flat[i] = list(`{i}`, name)
	end
	local app = open(flat)
	app:set_state("library-orders", { all = "recent", playlists = "custom" })
	app:click("#kind-playlists")
	app:frames(60)
	local out = left(app, "Harbour")
	expect(left(app, "Snow")).to_be(out)
	-- The folders come after the lists they hold.
	local deep = { list("1", "Harbour"), folder("s", "Seasons"), list("3", "Winter", { depth = 1 }), folder("c", "Coast", 1), list("5", "Snow", { depth = 2 }), list("6", "Tides") }
	app:set_state("playlists", deep)
	app:frames(60)
	local function stands()
		expect(left(app, "Harbour")).to_be(out)
		expect(left(app, "Seasons")).to_be(out)
		expect(left(app, "Winter")).to_be(out + 16)
		expect(left(app, "Coast")).to_be(out + 16)
		expect(left(app, "Snow")).to_be(out + 32)
		expect(left(app, "Tides")).to_be(out)
	end
	stands()
	app:click('#playlists >> role:button "Seasons"')
	app:frames(40)
	expect(app:has('#playlists >> "Snow"')).to_be(false)
	expect(left(app, "Tides")).to_be(out)
	app:click('#playlists >> role:button "Seasons"')
	app:frames(40)
	stands()
	-- Taken out of its folder a row moves back.
	app:set_state("playlists", { list("1", "Harbour"), folder("s", "Seasons"), list("3", "Winter"), folder("c", "Coast", 1), list("5", "Snow", { depth = 2 }), list("6", "Tides") })
	app:frames(60)
	expect(left(app, "Winter")).to_be(out)
	-- What a search finds is not in a folder.
	app:type("#library-search", "sno")
	app:frames(60)
	expect(left(app, "Snow")).to_be(out)
	expect(app:error()).to_be_nil()
end)

test("rows keep their places in a folder as the list scrolls", function()
	local playlists = { folder("s", "Seasons") }
	for i = 1, 60 do
		table.insert(playlists, list(`{i}`, `Row {i}`, { depth = if i <= 40 then 1 else 0 }))
	end
	local app = open(playlists)
	app:set_state("library-orders", { playlists = "custom" })
	app:click("#kind-playlists")
	app:frames(30)
	local inner = left(app, "Row 2")
	for _, by in { 1200, 1400, -1500, -2000 } do
		app:wheel("#library-scroll", { dy = by })
		app:frames(30)
		for i = 1, 60 do
			local x = left(app, `Row {i}`)
			if x >= 0 then
				expect(x).to_be(if i <= 40 then inner else inner - 16)
			end
		end
	end
	expect(app:error()).to_be_nil()
end)

test("a folder says how many playlists it holds", function()
	local app = open { folder("s", "Seasons"), list("a", "Winter", { depth = 1 }), folder("c", "Coast", 1), list("b", "Snow", { depth = 2 }), list("d", "Rain", { depth = 2 }), folder("e", "Nothing yet") }
	expect(app:tree('#playlists >> role:button "Seasons"')).to_contain("1 playlist, 1 folder")
	expect(app:tree('#playlists >> role:button "Coast"')).to_contain("2 playlists")
	expect(app:tree('#playlists >> role:button "Nothing yet"')).to_contain("0 playlists")
	expect(app:tree("#playlists")).never.to_contain('"Folder"')
	expect(app:error()).to_be_nil()
end)

test("an arrow leads to the chips that don't fit, and one leads back", function()
	local app = open({ list("a", "Harbour") }, nil, { albums = { card("album", "x", "Blue Rooms") }, artists = { card("artist", "y", "The Ferries") }, shows = { card("show", "z", "Low Water") } })
	local bar = words(app, "#sidebar", { "Your Library" })[1]
	local edge = bar.x + app:state("library-width")
	local function artists(): Box
		return words(app, "#library-kinds", { "Artists" })[1]
	end
	expect(app:has("#library-kinds-on")).to_be(true)
	expect(app:has("#library-kinds-back")).to_be(false)
	expect(artists().x + artists().w > edge - 24).to_be(true)
	app:click("#library-kinds-on")
	app:frames(60)
	expect(artists().x + artists().w < edge).to_be(true)
	expect(app:has("#library-kinds-on")).to_be(false)
	app:click("#library-kinds-back")
	app:frames(60)
	expect(app:has("#library-kinds-back")).to_be(false)
	-- The wheel goes there too.
	app:wheel("#library-kinds", { dy = 200 })
	app:frames(30)
	expect(app:has("#library-kinds-back")).to_be(true)
	app:click("#kind-artists")
	app:frames(60)
	expect(app:has("#kind-clear")).to_be(true)
	expect(app:has("#library-kinds-back")).to_be(false)
	expect(app:has("#library-kinds-on")).to_be(false)
	expect(app:has('#playlists >> "The Ferries"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a drag moves the chips and presses none of them", function()
	local app = open({ list("a", "Harbour") }, nil, { albums = { card("album", "x", "Blue Rooms") }, artists = { card("artist", "y", "The Ferries") }, shows = { card("show", "z", "Low Water") } })
	app:drag("#kind-shows", "#kind-playlists")
	app:frames(60)
	expect(app:has("#library-kinds-back")).to_be(true)
	expect(app:has("#kind-clear")).to_be(false)
	app:click("#kind-shows")
	app:frames(60)
	expect(app:has("#kind-clear")).to_be(true)
	expect(app:has('#playlists >> "Low Water"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("after Playlists come those of one's own and Spotify's, and a cross before it", function()
	local app = open { list("a", "Harbour"), list("b", "Discover", { owner = "Spotify", mine = false }), list("c", "Tides", { owner = "Alex", mine = false }) }
	app:click("#kind-playlists")
	app:frames(30)
	local chips = words(app, "#library-kinds", { "Show everything", "Playlists", "By you", "By Spotify" })
	expect(#chips).to_be(4)
	expect(chips[1].name).to_be("Show everything")
	expect(chips[2].name).to_be("Playlists")
	app:click("#library-kinds-on")
	app:frames(60)
	app:click("#kind-by-spotify")
	app:frames(30)
	expect(order(app, { "Harbour", "Discover", "Tides" })).to_equal { "Discover" }
	app:click("#library-kinds-back")
	app:frames(60)
	app:click("#kind-clear")
	app:frames(30)
	expect(#order(app, { "Harbour", "Discover", "Tides" })).to_be(3)
	expect(app:error()).to_be_nil()
end)

test("the head shows its fold button under the pointer, then plus, then expand", function()
	local app = open { list("a", "Harbour") }
	local title = words(app, "#sidebar", { "Your Library" })
	app:hover('#playlists >> "Harbour"')
	app:frames(30)
	local fold = words(app, "#fold-library", { "Collapse Your Library" })[1]
	expect(fold.w).to_be(40)
	local plus = words(app, "#sidebar", { "Create" })[1]
	local wide = words(app, "#expand-library", { "Expand Your Library" })[1]
	expect(plus.x < wide.x).to_be(true)
	expect(title[#title].x < plus.x).to_be(true)
	expect(app:tree("#fold-library")).never.to_contain("hidden")
	app:hover("#home")
	app:frames(30)
	expect(app:tree("#fold-library")).to_contain("hidden")
	expect(app:error()).to_be_nil()
end)

test("folded, the plus stays under the button that opens the library", function()
	local app = open({ list("a", "Harbour") }, nil, { albums = { card("album", "x", "Blue Rooms") } })
	expect(app:tree("#new-playlist-folded")).to_contain("hidden")
	app:hover('#playlists >> "Harbour"')
	app:frames(30)
	app:click("#fold-library")
	app:frames(60)
	local fold = words(app, "#fold-library", { "Open Your Library" })[1]
	local plus = words(app, "#new-playlist-folded", { "Create", "New playlist" })[1]
	expect(plus.y >= fold.y + fold.h).to_be(true)
	expect(math.abs(plus.x + plus.w / 2 - fold.x - fold.w / 2) < 1).to_be(true)
	app:click("#new-playlist-folded")
	app:frames(30)
	expect(app:has('role:menuitem "New playlist"') or app:has("#playlist-name")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a cover says play while the pointer is on its row", function()
	local app = open { list("a", "Harbour") }
	expect(app:has('#playlists >> "Play Harbour"')).to_be(false)
	app:hover('#playlists >> role:button "Harbour"')
	app:frames(20)
	app:click('#playlists >> "Play Harbour"')
	app:frames(20)
	expect(sent(app, "play_uri")[1].uri).to_be("spotify:playlist:a")
	-- It plays, and does not open the page.
	expect(#sent(app, "open")).to_be(0)
	expect(app:error()).to_be_nil()
end)

test("the search goes up with the rows and comes back with another part", function()
	local playlists = {}
	for i = 1, 60 do
		playlists[i] = list(`{i}`, `Row {i}`)
	end
	local app = open(playlists)
	local function top(): number
		return (words(app, "#sidebar", { "Search in Your Library", "Search in Playlists" })[1] or { y = -999 }).y
	end
	local rest = top()
	app:wheel("#library-scroll", { dy = 600 })
	app:frames(60)
	expect(top() < rest).to_be(true)
	app:click("#kind-playlists")
	app:frames(60)
	expect(top()).to_be(rest)
	expect(app:error()).to_be_nil()
end)

test("a friend's row plays, and leads to the friend", function()
	local app = open { list("a", "Harbour") }
	app:set_state("friends", { { id = "spotify:user:ana", name = "Ana", song = "Song 9", artists = "Somebody", uri = "spotify:track:9", playing = true, at = 0, context = "spotify:album:9", context_name = "Faraway" } })
	app:frames(20)
	app:click("#open-friends")
	app:frames(40)
	app:hover('#friends >> ~"Song 9"')
	app:frames(20)
	app:click('#friends >> "Play Song 9"')
	expect(sent(app, "play_song")[1].uri).to_be("spotify:track:9")
	app:click('#friends >> role:link "Ana"')
	app:frames(20)
	expect(sent(app, "open")[1].uri).to_be("spotify:user:ana")
	expect(app:error()).to_be_nil()
end)
