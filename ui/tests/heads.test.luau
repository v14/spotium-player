-- What stands at the top of pages and of the window: covers, titles, what is
-- counted, the names of the columns, and the way around.

local function with(of: any, changes: any?): any
	for key, value in (changes or {}) :: any do
		of[key] = value
	end
	return of
end

local function song(i: number): any
	return {
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:track:{i}`,
		name = `Song {i}`,
		artists = "Somebody",
		album = "Record",
		duration_ms = 61000,
		added = "Today",
		playable = true,
		liked = false,
	}
end

local function songs(count: number): { any }
	local out = {}
	for i = 1, count do
		out[i] = song(i)
	end
	return out
end

local function page(changes: any?): any
	return with({
		uri = "spotify:playlist:a",
		kind = "playlist",
		title = "Morning",
		owner = "Someone",
		color = "#336699",
		total = 60,
		duration_ms = 3660000,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	}, changes)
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

local function open(w: number, changes: any?): any
	local app: any = mount("test_entry.luau")
	app:resize(w, 986)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("rows", songs(60))
	app:set_state("page", page(changes))
	app:frames(60)
	return app
end

local function show(app: any, what: any)
	app:set_state("nav", { back = true, forward = false, uri = what.uri })
	app:set_state("place", what)
	app:frames(60)
end

type Box = { x: number, y: number, w: number, h: number }

local function box(app: any, id: string): Box
	local x, y, w, h = app:tree(id):split("\n")[1]:match(" (%-?%d+),(%-?%d+) (%d+)x(%d+)")
	return { x = tonumber(x) :: number, y = tonumber(y) :: number, w = tonumber(w) :: number, h = tonumber(h) :: number }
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

test("a cover grows with the page, and stops at both ends", function()
	local app = open(1720)
	local wide = box(app, "#page-cover")
	expect(wide.w).to_be(232)
	expect(wide.h).to_be(232)
	app:resize(960, 986)
	app:frames(60)
	local narrow = box(app, "#page-cover")
	expect(narrow.w < 232 and narrow.w >= 128).to_be(true)
	expect(narrow.h).to_be(narrow.w)
end)

test("a title is as large as its words leave room for", function()
	local app = open(1200)
	local short = box(app, "#page-title")
	expect(short.h >= 96).to_be(true)
	app:set_state("page", page({ title = "Everything that was ever played in the kitchen" }))
	app:frames(60)
	local long = box(app, "#page-title")
	expect(long.h < short.h).to_be(true)
	-- It ends inside the page, over the foot of the cover.
	local cover = box(app, "#page-cover")
	expect(long.x >= cover.x + cover.w).to_be(true)
	expect(long.x + long.w <= 1200).to_be(true)
	expect(long.y + long.h <= cover.y + cover.h).to_be(true)
	local kind = box(app, "#page-kind")
	expect(kind.y + kind.h <= long.y).to_be(true)
	expect(kind.y >= cover.y).to_be(true)
end)

test("a title without an end stays beside the cover", function()
	local app = open(960, { title = string.rep("Songs from the road ", 12), description = "Words about it." })
	local title, cover, count = box(app, "#page-title"), box(app, "#page-cover"), box(app, "#page-count")
	expect(title.y >= cover.y).to_be(true)
	expect(title.y + title.h <= count.y).to_be(true)
	expect(count.y + count.h <= cover.y + cover.h + 1).to_be(true)
end)

test("the header says what the page is, whose, how many songs and how long", function()
	local app = open(1280, { owner = "-", total = 1731, duration_ms = 307980000 })
	expect(app:text("#page-kind")).to_be("Playlist")
	expect(app:text("#page-owner")).to_be("-")
	expect(app:text("#page-count")).to_be("1,731 songs, 85 hr 33 min")
end)

test("the names of the columns end in a clock over a rule as wide as the rows", function()
	local app = open(1280)
	expect(app:tree("#sort-duration")).to_contain("img")
	-- Drawn, not written.
	expect(app:has('#labels >> "Length"')).to_be(false)
	local labels, rule = box(app, "#labels"), box(app, "#labels-rule")
	expect(rule.h).to_be(1)
	expect(rule.x).to_be(labels.x + 24)
	expect(rule.x + rule.w).to_be(labels.x + labels.w - 24)
end)

test("the date added shows on a wide page and gives way on a narrow one", function()
	local app = open(1280)
	expect(app:tree('#labels >> "Date added"')).never.to_contain("hidden")
	app:resize(800, 986)
	app:frames(60)
	expect(app:tree('#labels >> "Date added"')).to_contain("hidden")
	expect(app:has('#labels >> "Title"')).to_be(true)
end)

test("scrolled past its title, a page has its name and play button in a bar", function()
	local app = open(960)
	expect(app:tree("#slim-bar")).to_contain("hidden")
	app:scroll("#page", 900)
	app:frames(60)
	expect(app:tree("#slim-bar")).never.to_contain("hidden")
	expect(app:has('#slim-bar >> "Morning"')).to_be(true)
	expect(app:has("#slim-bar >> role:button")).to_be(true)
end)

test("the search field ends in a button for all there is", function()
	local app = open(1280)
	app:click("#search-browse")
	expect(sent(app, "open")[1]).to_equal({ uri = "spotify:browse" })
end)

test("the field forgets its words on another page and has them again on the way back", function()
	local app = open(1280)
	app:type("#search", "low")
	app:set_state("nav", { back = true, forward = false, uri = "spotify:search" })
	app:frames(30)
	expect(app:text("#search")).to_be("low")
	show(app, place("spotify:whats-new", "whats_new", "What's New"))
	expect(app:text("#search")).to_be("")
	app:set_state("nav", { back = false, forward = true, uri = "spotify:search" })
	app:frames(30)
	expect(app:text("#search")).to_be("low")
end)

test("what's new, friends and the account stand together at the right", function()
	local app = open(960)
	app:set_state("friends", { on = true, items = {} })
	app:frames(30)
	local bell, account = box(app, "#entry-whats-new"), box(app, "#account")
	expect(bell.y + bell.h / 2).to_be(account.y + account.h / 2)
	expect(bell.x + bell.w <= account.x).to_be(true)
	expect(account.x + account.w > 940).to_be(true)
	app:click("#entry-whats-new")
	expect(sent(app, "open")[1]).to_equal({ uri = "spotify:whats-new" })
end)

test("the way back stands clear of the window's own buttons", function()
	for _, w in { 960, 1280, 1720 } do
		local app = open(w)
		expect(box(app, "#back").x >= 84).to_be(true)
		local home, search = box(app, "#home"), box(app, "#search")
		expect(box(app, "#forward").x + 32 <= home.x).to_be(true)
		expect(search.x + search.w <= box(app, "#entry-whats-new").x).to_be(true)
	end
end)

test("a song's page stands as a playlist does", function()
	local app = open(1280)
	local cover = box(app, "#page-cover")
	show(app, place("spotify:track:1:page", "song", "Hollow", { subtitle = "Somebody" }))
	expect(app:text("#place-kind")).to_be("Song")
	expect(box(app, "#place-cover")).to_equal(cover)
	expect(box(app, "#place-title").h >= 96).to_be(true)
end)

test("a radio counts its songs under its name, and nothing twice", function()
	local app = open(1280)
	local radio = place("spotify:radio:track:1", "radio", "Golden Weather", {
		subtitle = "Radio",
		facts = { { label = "Songs", value = "50" }, { label = "Length", value = "3 h 12 min" } },
		playable = true,
	})
	show(app, radio)
	expect(app:text("#place-kind")).to_be("Radio")
	expect(app:text("#place-subtitle")).to_be("50 songs, 3 hr 12 min")
	expect(app:has('"Length"')).to_be(false)
end)

test("a list of songs keeps the place of its play button while it loads", function()
	local app = open(1280)
	local radio = place("spotify:radio:track:1", "radio", "Golden Weather", { loading = true })
	show(app, radio)
	expect(app:tree("#place-play")).to_contain("disabled")
	local before = box(app, "#place-actions")
	show(app, with(table.clone(radio), { loading = false, playable = true, empty = "Nothing" }))
	expect(app:tree("#place-play")).never.to_contain("disabled")
	expect(box(app, "#place-actions")).to_equal(before)
end)

test("the wheel moves the page from words that lead nowhere", function()
	local app = open(1280)
	app:scroll('role:option "Song 2, Somebody" >> "Record"', 900)
	app:frames(60)
	expect(app:tree("#slim-bar")).never.to_contain("hidden")
end)
