-- The playlist page against the shared state of docs/bridge.md.

local function song(i: number, changes: any?): any
	local row: any = {
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:track:{i}`,
		name = `Song {i}`,
		artists = "Somebody",
		album = "Record",
		duration_ms = 61000,
		added = "Today",
		explicit = false,
		playable = true,
		liked = false,
	}
	for key, value in (changes or {}) :: any do
		row[key] = value
	end
	return row
end

local function songs(n: number): { any }
	local rows = {}
	for i = 1, n do
		rows[i] = song(i)
	end
	return rows
end

local function page(changes: any?): any
	local out: any = {
		uri = "spotify:playlist:a",
		kind = "playlist",
		title = "Morning",
		owner = "Someone",
		color = "#336699",
		total = 3,
		duration_ms = 183000,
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

local function player(changes: any?): any
	local out: any = {
		uri = "spotify:track:1",
		row = "r1",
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

local function open(changes: any?, rows: { any }?): any
	local app: any = mount("test_entry.luau")
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("rows", rows or songs(3))
	app:set_state("page", page(changes))
	app:frames(30)
	return app
end

-- The filter is a glass until it is used.
local function filter(app: any, words: string)
	app:click("#filter-box")
	app:frames(30)
	app:type("#filter", words)
end

local function last(app: any, name: string): any
	local found = nil
	for _, action in app:state("sent") do
		if action.name == name then
			found = action.arg or true
		end
	end
	return found
end

local function times(app: any, name: string): number
	local n = 0
	for _, action in app:state("sent") do
		n += if action.name == name then 1 else 0
	end
	return n
end

-- Let real time pass: `ui.debounced` and `ui.now` go by the clock, which
-- `frames` does not move.
local function rest(app: any, ms: number)
	app:wait("#never", { timeout_ms = ms })
end

test("a page shows its title, owner, count and songs", function()
	local app = open()
	expect(app:text("#page-title")).to_be("Morning")
	expect(app:has('~"3 songs"')).to_be(true)
	expect(app:count("role:option")).to_be(3)
	expect(app:error()).to_be_nil()
end)

test("without a header picture the cover stands in, and with one it goes", function()
	local app = open()
	expect(app:has("#page-cover")).to_be(true)
	expect(app:has("#header-picture")).to_be(false)
	app:set_state("page", page({ header_image = "demo/covers/header-01.jpg" }))
	app:frames(40)
	expect(app:has("#header-picture")).to_be(true)
	expect(app:has("#page-cover")).to_be(false)
	expect(app:text("#page-title")).to_be("Morning")
end)

test("a header picture that does not load gives way to the cover", function()
	local app = open({ header_image = "demo/covers/not-there.jpg" })
	expect(app:wait("#page-cover", { timeout_ms = 3000 })).to_be(true)
	expect(app:text("#page-title")).to_be("Morning")
end)

test("a chip is asked for once, and shows which one is pending", function()
	local app = open()
	local items = { { id = "calm", label = "Calm" }, { id = "bright", label = "Bright" } }
	expect(app:has("#chip-calm")).to_be(false)
	app:set_state("chips", { kind = "tuning", items = items })
	app:frames(30)
	app:click("#chip-calm")
	expect(last(app, "chip").id).to_be("calm")
	app:set_state("chips", { kind = "tuning", items = items, pending = "calm" })
	app:frames(30)
	expect(app:tree("#chip-calm")).to_contain("img")
	expect(app:tree("#chip-bright")).never.to_contain("img")
	app:click("#chip-calm")
	expect(times(app, "chip")).to_be(1)
	app:set_state("chips", { kind = "tuning", items = items, selected = "calm" })
	app:frames(30)
	expect(app:tree("#chip-calm")).never.to_contain("img")
	-- The selected one again clears it: the app does that from the same action.
	app:click("#chip-calm")
	expect(times(app, "chip")).to_be(2)
end)

test("the arrow to the rest of the chips stands in their line", function()
	local app = open()
	local items = {}
	for i = 1, 40 do
		items[i] = { id = `c{i}`, label = `Chip number {i}` }
	end
	app:set_state("chips", { kind = "tuning", items = items })
	app:frames(60)
	local function box(target: string): (number, number)
		local y, h = app:tree(target):match("[%d%-]+,([%d%-]+) %d+x(%d+)")
		return tonumber(y) :: number, tonumber(h) :: number
	end
	local top, high = box("#chips")
	local y, h = box("#chips-on")
	expect(high).to_be(48)
	-- Beside the chips, which have 8 under them.
	expect(y).to_be(top + (40 - h) / 2)
	expect(app:error()).to_be_nil()
end)

test("typing in the filter asks for it, and the cross clears it", function()
	local app = open()
	filter(app, "lan")
	rest(app, 200)
	expect(last(app, "filter").text).to_be("lan")
	app:set_state("rows", {})
	app:set_state("page", page({ filter = "lan", total = 0 }))
	app:frames(30)
	expect(app:has('~"No songs match"')).to_be(true)
	app:click("#filter-clear")
	rest(app, 200)
	expect(last(app, "filter").text).to_be("")
end)

test("command F puts the filter in focus, after a change of page too", function()
	local app = open()
	app:set_state("page", page({ uri = "spotify:playlist:b", title = "Evening" }))
	app:frames(60)
	app:command("filter-songs")
	app:frames(40)
	expect(app:tree("#filter")).to_contain("focused")
end)

test("the page's own filter shows in the field", function()
	local app = open({ filter = "kept" })
	expect(app:text("#filter")).to_be("kept")
end)

test("rows on their way turn into songs in place", function()
	local rows = {}
	for i = 1, 400 do
		rows[i] = { id = `r{i}`, position = i - 1, loaded = false }
	end
	local app = open({ total = 400 }, rows)
	expect(app:count('role:option "Loading"') > 3).to_be(true)
	expect(last(app, "rows_shown").first).to_be(0)
	local before = app:count("role:option")
	app:set_state("rows", songs(400))
	app:frames(60)
	expect(app:has('role:option "Loading"')).to_be(false)
	expect(app:has('role:option "Song 1, Somebody"')).to_be(true)
	expect(app:count("role:option")).to_be(before)
end)

test("scrolling says which rows are on screen, and only those are built", function()
	local app = open({ total = 5000 }, songs(5000))
	for _ = 1, 20 do
		app:scroll("#page", 5000)
		app:frames(1)
	end
	rest(app, 400)
	local shown = last(app, "rows_shown")
	expect(shown.first > 1500).to_be(true)
	expect(shown.last - shown.first < 30).to_be(true)
	expect(app:count("role:option") < 80).to_be(true)
	-- Twenty steps in a third of a second: at most one message each 80 ms.
	expect(times(app, "rows_shown") < 10).to_be(true)
end)

test("a click selects, a double click and Enter play", function()
	local app = open()
	app:click('role:option "Song 2, Somebody"')
	app:frames(2)
	expect(app:tree('role:option "Song 2, Somebody"')).to_contain("focused")
	expect(times(app, "play_row")).to_be(0)
	app:double_click('role:option "Song 2, Somebody"')
	expect(last(app, "play_row").id).to_be("r2")
	app:key("ArrowDown")
	app:key("Enter")
	expect(last(app, "play_row").id).to_be("r3")
end)

test("a song that cannot play does not", function()
	local app = open(nil, { song(1, { playable = false }), song(2), song(3) })
	app:double_click('role:option "Song 1, Somebody"')
	expect(times(app, "play_row")).to_be(0)
end)

test("the menu of a song", function()
	local app = open()
	app:right_click('role:option "Song 2, Somebody"')
	app:frames(20)
	app:click('"Add to queue"')
	expect(last(app, "queue_add").uri).to_be("spotify:track:2")
end)

test("a right click on a row's heart opens no menu, and the next one on the row does", function()
	local app = open()
	local row = 'role:option "Song 2, Somebody"'
	app:hover(row)
	app:frames(10)
	app:right_click(`{row} >> "Add to Liked Songs"`)
	app:frames(40)
	expect(app:has("#add-to-done")).to_be(true)
	expect(app:has("role:menuitem")).to_be(false)
	expect(times(app, "like")).to_be(0)
	app:key("Escape")
	app:frames(40)
	app:right_click(row)
	app:frames(20)
	expect(app:has('"Add to queue"')).to_be(true)
end)

test("play and pause: the button, the space bar and the state", function()
	local app = open()
	app:click("#play-page")
	expect(times(app, "play_page")).to_be(1)
	app:set_state("player", player())
	app:frames(30)
	expect(app:has('#player >> "Pause"')).to_be(true)
	expect(app:text("#now-title")).to_contain("Song 1")
	app:click("#toggle")
	app:key("Space")
	expect(times(app, "toggle")).to_be(2)
	app:set_state("player", player({ playing = false }))
	app:frames(30)
	expect(app:has('#player >> "Play"')).to_be(true)
end)

test("space in the filter types a space", function()
	local app = open()
	filter(app, "a")
	app:key("Space")
	app:frames(30)
	expect(times(app, "toggle")).to_be(0)
end)

test("the position goes on by itself while it runs", function()
	local app = open()
	app:set_state("player", player())
	app:set_state("position", { ms = 5000, stamp = 1, running = true })
	app:frames(5)
	expect(app:has('#player >> "0:05"')).to_be(true)
	expect(app:wait('#player >> "0:06"', { timeout_ms = 2000 })).to_be(true)
	app:set_state("position", { ms = 30000, stamp = 2, running = false })
	rest(app, 1200)
	expect(app:has('#player >> "0:30"')).to_be(true)
end)

test("the position is sent once, when it is let go", function()
	local app = open()
	app:set_state("player", player())
	app:frames(30)
	app:drag("#position", "#next")
	expect(times(app, "seek")).to_be(1)
end)

test("the DJ talking is said, and goes when the song starts", function()
	local app = open()
	app:set_state("player", player({ dj = "Here is something slow." }))
	app:frames(40)
	expect(app:has("#dj")).to_be(true)
	expect(app:has('~"Here is something slow."')).to_be(true)
	app:set_state("player", player())
	app:frames(60)
	expect(app:has("#dj")).to_be(false)
end)

test("an empty page, one that failed, and one on its way", function()
	local app = open({ total = 0 }, {})
	expect(app:has('"No songs here yet"')).to_be(true)
	app:set_state("page", page({ total = 0, error = "Spotify did not answer." }))
	app:frames(40)
	expect(app:has('"Spotify did not answer."')).to_be(true)
	app:click("#retry")
	expect(times(app, "retry_page")).to_be(1)
	app:set_state("page", page({ total = 0, loading = true }))
	app:frames(40)
	expect(app:has("#retry")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("nothing asked for optional is needed", function()
	local app: any = mount("test_entry.luau")
	app:set_state("session", { status = "ready" })
	app:frames(10)
	app:set_state("rows", { { id = "x", position = 0, loaded = true, uri = "spotify:track:x", name = "Bare", artists = "", duration_ms = 0, explicit = false, playable = true, liked = false } })
	app:set_state("page", { uri = "spotify:album:x", kind = "album", title = "Bare", total = 1, loading = false, filter = "", sort = "custom", descending = false })
	app:frames(40)
	expect(app:text("#page-title")).to_be("Bare")
	expect(app:error()).to_be_nil()
end)

test("DJ's page has its words and no songs, and picks something else", function()
	local app = open({ title = "DJ", is_dj = true, total = 0, duration_ms = 0 }, {})
	for _, id in { "#songs", "#labels", "#shuffle-page", "#filter-box", "#find-songs", "#page-count" } do
		expect(app:has(id) and app:text(id) ~= "").to_be(false)
	end
	expect(app:has("#dj-hint")).to_be(true)
	expect(app:has("#dj-next")).to_be(false)
	-- It isn't playing yet, so both start it.
	app:click("#play-page")
	expect(times(app, "play_page")).to_be(1)
	app:set_state("player", player({ is_dj = true, dj = "" }))
	app:frames(40)
	expect(app:has("#dj-talks")).to_be(true)
	expect(app:has("#dj-page-words")).to_be(false)
	app:set_state("player", player({ is_dj = true, dj = "Here is something slow." }))
	app:frames(40)
	expect(app:text("#dj-page-words")).to_be("Here is something slow.")
	-- They are not said twice.
	expect(app:has("#dj-words")).to_be(false)
	app:click("#dj-pick")
	expect(times(app, "dj_next")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("shuffle and repeat rest while DJ plays, and it can pick from anywhere", function()
	local app = open()
	app:set_state("player", player({ is_dj = true }))
	app:frames(30)
	expect(app:tree("#shuffle")).to_contain("disabled")
	expect(app:tree("#repeat")).to_contain("disabled")
	app:click("#dj-next")
	expect(times(app, "dj_next")).to_be(1)
	app:set_state("player", player())
	app:frames(30)
	expect(app:has("#dj-next")).to_be(false)
	expect(app:tree("#shuffle"):find("disabled") == nil).to_be(true)
end)
