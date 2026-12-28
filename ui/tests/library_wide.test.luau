-- The library grown over the page: one library, the page kept under it, the
-- folders that open in it.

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

local DAY = 86400000
local NOON = DAY / 2
local LISTS = {
	list("a", "Harbour", { added = 20000 * DAY + NOON, played = 20400 * DAY + NOON }),
	folder("s", "Seasons"),
	list("w", "Winter", { depth = 1, added = 20100 * DAY + NOON }),
	folder("c", "Coast", 1),
	list("n", "Snow", { depth = 2 }),
	list("t", "Tides", { added = 20300 * DAY + NOON }),
}

local function page(): (any, { any })
	local rows = {}
	for i = 1, 60 do
		rows[i] = {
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
	end
	return {
		uri = "spotify:playlist:a",
		kind = "playlist",
		title = "A long title that would jump about",
		owner = "Robin",
		total = 60,
		duration_ms = 183000,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	},
		rows
end

local function open(w: number?, view: string?): any
	local app: any = mount("test_entry.luau")
	app:resize(w or 1280, 820)
	app:set_state("library-view", view or "list")
	app:set_state("library-folded", false)
	app:set_state("library-orders", { all = "custom", playlists = "custom" })
	app:set_state("library-orders-turned", {})
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", LISTS)
	app:set_state("account", { pins = {}, hidden_artists = {}, left_out = {}, finished = {}, folders = true })
	local about, rows = page()
	app:set_state("rows", rows)
	app:set_state("page", about)
	app:frames(60)
	return app
end

local function widen(app: any)
	app:click("#expand-library")
	app:frames(60)
end

-- A command by its name, from the palette.
local function run(app: any, name: string)
	app:command("find-anything")
	app:frames(30)
	app:type("#palette-field", name)
	app:frames(5)
	app:key("Enter")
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

type Box = { x: number, y: number, w: number, h: number }
local function box(app: any, on: string): Box
	local x, y, w, h = (app:tree(on) :: string):match(" (%-?%d+),(%-?%d+) (%d+)x(%d+)")
	return { x = tonumber(x) or -1, y = tonumber(y) or -1, w = tonumber(w) or -1, h = tonumber(h) or -1 }
end

local function gone(app: any, on: string): boolean
	return not app:has(on) or (app:tree(on) :: string):find("^[^\n]*hidden") ~= nil
end

-- The names of the rows, top to bottom.
local function rows(app: any): { string }
	local out = {}
	for name in (app:tree("#playlists") :: string):gmatch('button "([^"\n]*)"') do
		name = (name :: string):match("^(.-), ") or name
		if not (name:find("^Unfold ") or name:find("^Fold ") or name:find("^Play ")) then
			table.insert(out, name)
		end
	end
	return out
end

test("the library grows over the page and back, and there is only one", function()
	local app = open()
	local _, twice = (app:tree() :: string):gsub('"Harbour" ', "")
	local small, card = box(app, "#sidebar"), box(app, "#card")
	app:click("#expand-library")
	local last, steps = small.w, 0
	for _ = 1, 60 do
		app:frames(1)
		local now = box(app, "#sidebar").w
		expect(now >= last).to_be(true)
		if now > last then
			steps += 1
		end
		last = now
		-- The page is as large as it was, and stays where it was.
		expect(box(app, "#card")).to_equal(card)
	end
	expect(steps > 4).to_be(true)
	expect(last).to_be(1280 - 16)
	local _, wide = (app:tree() :: string):gsub('"Harbour" ', "")
	expect(wide <= twice).to_be(true)
	expect(gone(app, "#page-side")).to_be(true)
	expect(app:has("#library-page")).to_be(false)
	expect(app:has('role:button "Minimize Your Library"')).to_be(true)

	app:click("#expand-library")
	app:frames(60)
	expect(box(app, "#sidebar")).to_equal(small)
	expect(gone(app, "#page-side")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("the page's top is not measured again while the library grows over it", function()
	local app = open()
	local width = app:state("page-width")
	for _ = 1, 2 do
		app:click("#expand-library")
		for _ = 1, 40 do
			app:frames(1)
			expect(app:state("page-width")).to_be(width)
		end
	end
	expect(width).to_be(box(app, "#card").w)
	expect(app:error()).to_be_nil()
end)

test("the page is where it was when the library shrinks", function()
	local app = open()
	app:wheel("#page", { dy = 900 })
	app:frames(30)
	local before: string = app:tree("#card")
	widen(app)
	app:key("Escape")
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(272)
	expect(app:tree("#card")).to_be(before)
	expect(#sent(app, "open")).to_be(0)
	expect(app:error()).to_be_nil()
end)

test("what is pressed in the wide library is the library's, and opens over it", function()
	local app = open()
	widen(app)
	-- Far to the right of where the sidebar ends.
	local row = box(app, '#playlists >> role:button "Tides"')
	expect(row.w > 1000).to_be(true)
	app:click('#playlists >> role:button "Tides"')
	app:frames(60)
	expect(sent(app, "open")[1]).to_equal { uri = "spotify:playlist:t" }
	expect(box(app, "#sidebar").w).to_be(272)
	expect(app:error()).to_be_nil()
end)

test("Back, the lyrics and the commands lead out of the wide library, and into it", function()
	local app = open()
	expect(app:tree("#back")).to_contain("disabled")
	widen(app)
	expect(app:tree("#back")).never.to_contain("disabled")
	app:click("#back")
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(272)
	expect(#sent(app, "go")).to_be(0)
	run(app, "All albums")
	expect(box(app, "#sidebar").w).to_be(1264)
	expect(app:has("#kind-clear")).to_be(true)
	expect(app:tree("#kind-albums")).to_contain("pressed")
	app:set_state("lyrics-open", true)
	app:frames(60)
	expect(app:state("library-wide")).to_be(false)
	-- Folded, it grows as well, and folds again after it.
	app:command("fold-library")
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(72)
	run(app, "All artists")
	expect(box(app, "#sidebar").w).to_be(1264)
	app:key("Escape")
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(72)
	-- Asked to fold while it is wide it takes its usual size.
	run(app, "All podcasts")
	app:command("fold-library")
	app:frames(60)
	expect(box(app, "#sidebar").w).to_be(272)
	expect(app:error()).to_be_nil()
end)

test("wide, its rows say when things were added and played", function()
	local app = open()
	expect(gone(app, "#library-labels")).to_be(true)
	widen(app)
	expect(app:tree('#playlists >> role:button "Harbour"')).to_contain("4 Oct 2024")
	expect(app:tree('#playlists >> role:button "Harbour"')).to_contain("8 Nov 2025")
	local label = box(app, '#library-labels >> role:button "Sort by date added"')
	local cell = box(app, '#playlists >> role:button "Harbour" >> "4 Oct 2024"')
	expect(cell.x).to_be(label.x)
	app:click('#library-labels >> role:button "Sort by title"')
	app:frames(20)
	expect(app:state("library-orders").all).to_be("name")
	app:set_state("library-view", "compact")
	app:frames(30)
	expect(app:tree('#playlists >> ~"Harbour, "')).to_contain("4 Oct 2024")
	-- However deep a row lies, its second line stands where the others do.
	local first = box(app, '#playlists >> ~"Harbour, " >> "Playlist · Robin"').x
	expect(box(app, '#playlists >> ~"Snow, " >> "Playlist · Robin"').x).to_be(first)
	expect(box(app, '#playlists >> role:button "Seasons" >> "1 playlist, 1 folder"').x).to_be(first)
	app:set_state("library-view", "grid")
	app:frames(30)
	expect(gone(app, "#library-labels")).to_be(true)
	expect(app:tree("#playlists")).to_contain("Harbour")
	app:set_state("library-view", "list")
	expect(app:error()).to_be_nil()
end)

test("a folder opens in the wide library, and Back leads out of it", function()
	local app = open()
	app:click("#kind-playlists")
	app:frames(30)
	-- Beside the page it folds.
	app:click('#playlists >> role:button "Seasons"')
	app:frames(30)
	expect(rows(app)).to_equal { "Liked Songs", "Harbour", "Seasons", "Tides" }
	widen(app)
	app:click('#playlists >> role:button "Seasons"')
	app:frames(30)
	expect(rows(app)).to_equal { "Winter", "Coast", "Snow" }
	expect(app:has('#sidebar >> role:heading "Seasons"')).to_be(true)
	app:click('#playlists >> role:button "Coast"')
	app:frames(30)
	expect(rows(app)).to_equal { "Snow" }
	app:click("#library-folder-back")
	app:frames(30)
	expect(rows(app)).to_equal { "Winter", "Coast", "Snow" }
	-- Its caret folds it there too.
	app:click('#playlists >> role:button "Fold Coast"')
	app:frames(30)
	expect(rows(app)).to_equal { "Winter", "Coast" }
	app:click('#playlists >> role:button "Unfold Coast"')
	app:frames(30)
	app:type("#library-search", "s")
	app:frames(30)
	-- Tides and Liked Songs have one as well, and are not in it.
	expect(rows(app)).to_equal { "Snow" }
	app:set_state("library-text", "")
	app:frames(30)
	app:click("#back")
	app:frames(30)
	expect(rows(app)).to_equal { "Liked Songs", "Harbour", "Seasons", "Tides" }
	expect(app:state("library-wide")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("as covers, folders stand among the lists and open too", function()
	local app = open(nil, "grid")
	widen(app)
	expect(app:has('#playlists >> ~"Seasons, 1 playlist"')).to_be(true)
	-- What lies in one is not beside it.
	expect(app:tree("#playlists")).never.to_contain("Winter")
	app:click('#playlists >> ~"Seasons, 1 playlist"')
	app:frames(30)
	expect(app:tree("#playlists")).to_contain("Winter")
	expect(app:tree("#playlists")).never.to_contain("Harbour")
	-- One that is taken away closes.
	app:set_state("playlists", { LISTS[1], LISTS[6] })
	app:frames(30)
	expect(app:tree("#playlists")).to_contain("Harbour")
	expect(app:has("#library-folder-back")).to_be(false)
	app:set_state("library-view", "list")
	expect(app:error()).to_be_nil()
end)

test("out of a folder one is where one was", function()
	local app = open()
	local many = {}
	for i = 1, 60 do
		many[i] = if i == 40 then folder("s", "Seasons") else list(`{i}`, `Row {i}`, { depth = if i == 41 then 1 else 0 })
	end
	app:set_state("playlists", many)
	widen(app)
	app:wheel("#library-scroll", { dy = 1900 })
	app:frames(30)
	local y = box(app, '#playlists >> role:button "Seasons"').y
	app:click('#playlists >> role:button "Seasons"')
	app:frames(30)
	expect(rows(app)).to_equal { "Row 41" }
	app:key("Escape")
	app:frames(30)
	expect(box(app, '#playlists >> role:button "Seasons"').y).to_be(y)
	expect(app:error()).to_be_nil()
end)
