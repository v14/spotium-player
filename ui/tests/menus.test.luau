-- Menus: the pointer's way from a line to the menu beside it, lists that
-- scroll, and the menu of a right click.

local aim = require("../ds/aim")

-- The pointer's way ----------------------------------------------------------

-- A menu of lines 30 high from (0, 0), 208 wide. Lines 3 and 6 open menus,
-- each beside the first at the height given.
local W, H, LINES = 208, 30, 12

type Way = { shown: () -> any, go: (x: number, y: number, ms: number) -> (), rest: (ms: number) -> (), seen: { any }, aim: any }

local function way(box: any): Way
	local now, shown = 0, nil :: any
	local due: { { at: number, act: () -> (), off: boolean } } = {}
	local seen: { any } = {}
	local it = aim.new {
		shown = function()
			return shown
		end,
		show = function(id)
			if shown ~= id then
				shown = id
				table.insert(seen, id or "none")
			end
		end,
		box = function()
			return if shown then box else nil
		end,
		after = function(ms, act)
			local one = { at = now + ms, act = act, off = false }
			table.insert(due, one)
			return function()
				one.off = true
			end
		end,
	}
	local x, y, over = -50, -50, nil :: number?
	local function rest(ms: number)
		now += ms
		for _, one in table.clone(due) do
			if not one.off and one.at <= now then
				one.off = true
				one.act()
			end
		end
	end
	local function put(tx: number, ty: number)
		x, y = tx, ty
		local inside = x >= 0 and x < W and y >= 0 and y < H * LINES
		local line: number? = if inside then math.floor(y / H) + 1 else nil
		if line ~= over then
			if over then
				it.leave(over)
			end
			over = line
			if line then
				it.enter { id = line, opens = line == 3 or line == 6 }
			end
		end
		if inside then
			it.move { x = x, y = y }
		else
			it.out()
		end
	end
	return {
		aim = it,
		seen = seen,
		rest = rest,
		shown = function()
			return shown
		end,
		-- In a straight line, a step every 8 ms.
		go = function(tx, ty, ms)
			local fx, fy = x, y
			local steps = math.max(math.floor(ms / 8), 1)
			for i = 1, steps do
				rest(8)
				put(fx + (tx - fx) * i / steps, fy + (ty - fy) * i / steps)
			end
		end,
	}
end

local RIGHT = { x = 206, y = 60, w = 256, h = 420 }
local LEFT = { x = -254, y = 60, w = 256, h = 420 }

local function at_third(box: any): Way
	local it = way(box)
	it.go(100, 75, 80)
	it.rest(100)
	return it
end

test("a line opens its menu shortly after the pointer comes, not as it passes", function()
	local it = way(RIGHT)
	it.go(60, 75, 8)
	expect(it.shown()).to_be_nil()
	it.rest(100)
	expect(it.shown()).to_be(3)
	local by = way(RIGHT)
	by.go(60, 5, 8)
	by.go(60, 340, 60)
	by.rest(400)
	expect(#by.seen).to_be(0)
end)

test("a straight way to any line beside keeps the menu open, at any speed", function()
	for _, box in { RIGHT, LEFT } do
		local to = if box == RIGHT then 212 else -4
		for _, ms in { 40, 120, 300, 700, 1500 } do
			for _, y in { 65, 180, 270, 345, 470 } do
				local it = at_third(box)
				it.go(to, y, ms)
				expect(it.seen).to_equal { 3 }
				it.rest(1000)
				expect(it.shown()).to_be(3)
			end
		end
	end
end)

test("resting on another line takes its turn, in a moment", function()
	local it = at_third(RIGHT)
	-- Straight down is no way to the menu.
	it.go(100, 165, 60)
	expect(it.shown()).to_be(3)
	it.rest(120)
	expect(it.seen).to_equal { 3, 6 }
	-- Set out for the menu and stopped half way there.
	local half = at_third(RIGHT)
	half.go(150, 165, 120)
	expect(half.shown()).to_be(3)
	half.rest(200)
	expect(half.shown()).to_be(3)
	half.rest(120)
	expect(half.shown()).to_be(6)
	-- A line that opens nothing closes what is open.
	local plain = at_third(RIGHT)
	plain.go(100, 105, 40)
	plain.rest(120)
	expect(plain.seen).to_equal { 3, "none" }
end)

test("a bend on the way there is still the way there", function()
	local it = at_third(RIGHT)
	it.go(140, 160, 100)
	it.go(170, 165, 60)
	it.go(212, 280, 160)
	it.rest(1000)
	expect(it.seen).to_equal { 3 }
end)

test("turning back from the menu gives the line under the pointer its turn", function()
	local it = at_third(RIGHT)
	it.go(180, 160, 120)
	it.go(60, 165, 160)
	it.rest(100)
	expect(it.shown()).to_be(6)
end)

test("coming back out of the menu follows the lines again", function()
	local it = at_third(RIGHT)
	it.go(230, 105, 120)
	it.rest(2000)
	expect(it.shown()).to_be(3)
	it.go(120, 105, 120)
	it.rest(120)
	expect(it.shown()).to_be_nil()
end)

test("a press opens a menu at once, and none is opened later by a line that was left", function()
	local it = way(RIGHT)
	it.go(60, 75, 8)
	it.aim.show(3)
	expect(it.shown()).to_be(3)
	it.rest(500)
	expect(it.seen).to_equal { 3 }
	local gone = way(RIGHT)
	gone.go(60, 75, 8)
	gone.go(-40, 75, 8)
	gone.rest(500)
	expect(#gone.seen).to_be(0)
end)

-- Add to playlist ------------------------------------------------------------

local function song(i: number, changes: any?): any
	local row: any = {
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:track:{i}`,
		name = `Song {i}`,
		artists = "Somebody",
		artist_uris = { "spotify:artist:1" },
		album = "Record",
		album_uri = "spotify:album:1",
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

local function open(rows: { any }?): any
	local app: any = mount("test_entry.luau")
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("rows", rows or { song(1), song(2), song(3) })
	app:set_state("page", {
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
	})
	app:frames(30)
	return app
end

local function every(app: any, name: string): { any }
	local out = {}
	for _, action in app:state("sent") do
		if action.name == name then
			table.insert(out, action.arg or true)
		end
	end
	return out
end

local function playlists(app: any, n: number)
	local out = {}
	for i = 1, n do
		local folder = i % 25 == 0
		out[i] = {
			id = `p{i}`,
			uri = if folder then `spotify:folder:{i}` else `spotify:playlist:p{i}`,
			name = if folder then `Folder {i}` else `List {i}`,
			owner = "Robin",
			mine = true,
			can_edit = not folder,
			depth = 0,
			folder = folder,
		}
	end
	app:set_state("playlists", out)
end

local SONG = 'role:option "Song 2, Somebody"'
local ADD = 'role:menuitem "Add to playlist"'

local function add_menu(app: any)
	app:right_click(SONG)
	app:frames(20)
	app:click(ADD)
	app:frames(30)
	app:wait("#add-find", { timeout_ms = 2000 })
end

test("Add to playlist opens under the pointer after a moment, and on a press at once", function()
	local app = open()
	playlists(app, 4)
	app:right_click(SONG)
	app:frames(20)
	app:hover(ADD)
	app:wait('role:menuitem "List 1"', { timeout_ms = 2000 })
	app:key("Escape")
	app:key("Escape")
	app:frames(40)
	add_menu(app)
	expect(app:has('role:menuitem "New playlist"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("every playlist is there, and the list scrolls to the last under its field", function()
	local app = open()
	playlists(app, 200)
	add_menu(app)
	-- Only what shows is built.
	expect(app:count("role:menuitem") < 60).to_be(true)
	expect(app:has('role:menuitem "List 199"')).to_be(false)
	app:scroll("#add-list", 20000)
	app:frames(40)
	expect(app:has('role:menuitem "List 199"')).to_be(true)
	-- The field did not go with it.
	expect(app:tree("#add-find")).never.to_contain("hidden")
	app:click('role:menuitem "List 199"')
	app:wait("#add-list", { gone = true, timeout_ms = 2000 })
	expect(every(app, "playlist_add")).to_equal { { uri = "spotify:playlist:p199", uris = { "spotify:track:2" } } }
	expect(app:error()).to_be_nil()
end)

test("a playlist is found and chosen with the keys alone", function()
	local app = open()
	playlists(app, 200)
	add_menu(app)
	app:frames(10)
	-- The field has the keys as soon as the menu is opened with a press.
	expect(app:tree("#add-find")).to_contain("focused")
	app:type("#add-find", "173")
	app:frames(10)
	expect(app:has('role:menuitem "List 173"')).to_be(true)
	expect(app:has('role:menuitem "List 2"')).to_be(false)
	app:key("Enter")
	app:wait("#add-find", { gone = true, timeout_ms = 2000 })
	expect(every(app, "playlist_add")).to_equal { { uri = "spotify:playlist:p173", uris = { "spotify:track:2" } } }
end)

test("the arrows bring a playlist into view", function()
	local app = open()
	playlists(app, 200)
	add_menu(app)
	for _ = 1, 45 do
		app:key("ArrowDown")
	end
	app:frames(10)
	-- Two lines stand over the list, and the folder at 25 takes no songs.
	expect(app:has('role:menuitem "List 44"')).to_be(true)
	app:key("Enter")
	app:wait("#add-find", { gone = true, timeout_ms = 2000 })
	expect(every(app, "playlist_add")).to_equal { { uri = "spotify:playlist:p44", uris = { "spotify:track:2" } } }
end)

-- The lines of the menu that is open, from top to bottom.
local function lines(app: any): { string }
	local out = {}
	local seen: { [string]: boolean } = {}
	-- Menu by menu: a tree of the whole window tells of only so many lines.
	for i = 1, 12 do
		local found, menu = pcall(app.tree, app, `role:menu[{i}]`)
		if not found then
			break
		end
		for line in menu:gmatch("[^\n]+") do
			local at, label = line:match('@(%d+) menuitem "([^"]+)"')
			-- A closed menu waits unseen until its thing has another.
			if at and not seen[at] and not line:find("hidden", 1, true) then
				seen[at] = true
				table.insert(out, label)
			end
		end
	end
	return out
end

local function right(app: any, on: string, at: any?): { string }
	app:right_click(on, at)
	app:frames(20)
	local out = lines(app)
	app:key("Escape")
	app:frames(40)
	return out
end

local function shown(app: any, label: string): boolean
	return table.find(lines(app), label) ~= nil
end

test("a menu in a menu beside a menu stays open to its last line", function()
	local app: any = mount("test_menus.luau")
	app:frames(5)
	app:right_click("#ground", { x = 60, y = 60 })
	app:frames(20)
	app:hover('role:menuitem "Two"')
	app:wait('role:menuitem "Two two"', { timeout_ms = 2000 })
	app:hover('role:menuitem "Two two"')
	app:wait('role:menuitem "Deep two"', { timeout_ms = 2000 })
	app:hover('role:menuitem "Deep two"')
	app:frames(90)
	expect(shown(app, "Two one")).to_be(true)
	app:click('role:menuitem "Deep two"')
	app:frames(40)
	expect(app:state("picked")).to_be("Deep two")
	expect(#lines(app)).to_be(0)
	expect(app:error()).to_be_nil()
end)

test("Escape closes one menu at a time", function()
	local app: any = mount("test_menus.luau")
	app:frames(5)
	app:right_click("#ground", { x = 60, y = 60 })
	app:frames(20)
	app:click('role:menuitem "Two"')
	app:frames(20)
	app:click('role:menuitem "Two two"')
	app:frames(20)
	expect(shown(app, "Deep one")).to_be(true)
	app:key("Escape")
	app:frames(40)
	expect(shown(app, "Deep one")).to_be(false)
	expect(shown(app, "Two one")).to_be(true)
	app:key("Escape")
	app:frames(40)
	expect(shown(app, "Two one")).to_be(false)
	expect(shown(app, "Three")).to_be(true)
	app:key("Escape")
	app:frames(40)
	expect(#lines(app)).to_be(0)
end)

-- Right clicks ---------------------------------------------------------------

local SONG_MENU = {
	"Add to playlist",
	"Add to Liked Songs",
	"Play",
	"Play next",
	"Add to queue",
	"Start radio",
	"Go to radio",
	"Go to artist",
	"Go to album",
	"Go to song",
	"Show credits",
	"Copy link",
}

test("a song's menu starts with the playlists, as Spotify's does", function()
	local app = open { song(1), song(2, { artist_uri = "spotify:artist:1" }), song(3) }
	expect(right(app, SONG)).to_equal(SONG_MENU)
	-- Wherever on the row it is.
	expect(right(app, `{SONG} >> "Song 2"`)).to_equal(SONG_MENU)
	expect(right(app, `{SONG} >> role:link "Somebody"`)).to_equal(SONG_MENU)
	expect(right(app, `{SONG} >> role:link "Record"`)).to_equal(SONG_MENU)
end)

local BY = { { name = "Ada", uri = "spotify:artist:a" }, { name = "Bo {x}", uri = "spotify:artist:b" }, { name = "Cy" } }

test("a song by several artists leads to each of them", function()
	local app = open { song(1, { artists = "Ada, Bo {x}, Cy", artist_uri = "spotify:artist:a", by = BY }) }
	local on = 'role:option "Song 1, Ada, Bo {x}, Cy"'
	app:right_click(on)
	app:frames(20)
	expect(shown(app, "Bo {x}")).to_be(false)
	app:hover('role:menuitem "Go to artist"')
	app:wait('role:menuitem "Bo {x}"', { timeout_ms = 2000 })
	-- Somebody without a page is not in it.
	expect(shown(app, "Ada")).to_be(true)
	expect(shown(app, "Cy")).to_be(false)
	app:click('role:menuitem "Bo {x}"')
	app:frames(20)
	local function opened(): string
		local all = app:state("sent")
		return all[#all].arg.uri
	end
	expect(opened()).to_be("spotify:artist:b")
	app:frames(60)
	-- Their names in the row lead there too, and still have the song's menu.
	app:click(`{on} >> role:link "Ada"`)
	expect(opened()).to_be("spotify:artist:a")
	expect(right(app, `{on} >> role:link "Ada"`)).to_equal(SONG_MENU)
	expect(app:error()).to_be_nil()
end)

test("several songs have one menu, with the playlists beside it", function()
	local app = open()
	playlists(app, 3)
	app:click('role:option "Song 1, Somebody"')
	app:key("shift+ArrowDown")
	app:frames(10)
	expect(right(app, SONG)).to_equal {
		"Add to playlist",
		"Add to Liked Songs",
		"Play",
		"Play next",
		"Add to queue",
		"Copy links",
	}
	add_menu(app)
	app:click('role:menuitem "List 3"')
	app:frames(30)
	expect(every(app, "playlist_add")).to_equal { { uri = "spotify:playlist:p3", uris = { "spotify:track:1", "spotify:track:2" } } }
end)

test("the player's cover and title have the song's menu, and its artist theirs", function()
	local PLAYER = {
		uri = "spotify:track:9",
		name = "Song 9",
		artists = "Somebody",
		artist_uri = "spotify:artist:1",
		album_uri = "spotify:album:1",
		duration_ms = 61000,
		playing = true,
		waiting = false,
		shuffling = false,
		smart = false,
		["repeat"] = "off",
		liked = true,
		volume = 0.5,
	}
	-- A new window each time: the tree tells of only so many lines, and the
	-- menus from before are in it.
	local function playing(): any
		local app = open()
		app:set_state("player", PLAYER)
		app:frames(60)
		return app
	end
	local of = right(playing(), "#now-title")
	expect(of[1]).to_be("Add to playlist")
	expect(of[2]).to_be("Remove from Liked Songs")
	expect(table.find(of, "Play")).to_be_nil()
	-- The cover, beside it.
	expect(right(playing(), "#now-title", { x = -30, y = 10 })).to_equal(of)
	local app = playing()
	local artist = right(app, "#now-artists")
	expect(artist[1]).to_be("Play")
	expect(table.find(artist, "Go to artist")).to_be_nil()
	expect(table.find(artist, "Discography") ~= nil).to_be(true)
	-- Each of several has the same lines.
	local duo = table.clone(PLAYER) :: any
	duo.by = BY
	app = open()
	app:set_state("player", duo)
	app:frames(60)
	expect(right(app, '#now-artists >> role:link "Bo {x}"')).to_equal(artist)
	expect(app:error()).to_be_nil()
end)

test("the top of a page has the page's menu", function()
	local app = open()
	local of = right(app, "#page-title")
	expect(of[1]).to_be("Play")
	expect(of[#of]).to_be("Refresh")
	expect(right(app, "#page-cover")).to_equal(of)
end)

-- A low window --------------------------------------------------------------

test("in the lowest window every pane and dialog keeps its foot in sight, and its list scrolls", function()
	local app = open()
	app:resize(760, 520)
	playlists(app, 60)
	local songs, rows, people = {}, {}, {}
	for i = 1, 20 do
		songs[i] = { name = `Song {i}` }
		rows[i] = song(100 + i)
		people[i] = { id = `g{i}`, name = `Guest {i}`, host = i == 1, me = i == 1 }
	end
	app:set_state("player", { uri = "spotify:track:1", title = "Song 1", playing = true, volume = 0.5, duration_ms = 1000 })
	app:set_state("check", { uri = "spotify:playlist:a", loading = false, read = 20, total = 20, twice = rows, missing = {} })
	app:set_state("jam", { host = true, pending = false, people = people, here = true, can_remove = true })
	-- The lowest thing of each that is not scrolled away.
	local cases: { { name: string, on: any, off: any, last: string } } = {
		{ name = "shortcuts-open", on = true, off = false, last = "#shortcuts >> role:scroll" },
		{ name = "palette-open", on = true, off = false, last = "#palette-list" },
		{ name = "check-open", on = true, off = false, last = "#check-done" },
		{ name = "jam-open", on = true, off = false, last = "#jam-leave" },
		{
			name = "upcoming",
			on = { uri = "spotify:prerelease:a", loading = false, name = "Later", songs = songs },
			off = nil,
			last = "#upcoming-close",
		},
	}
	for _, case in cases do
		app:set_state(case.name, case.on)
		app:frames(60)
		local top, high = app:tree(case.last):match("[%d%-]+,([%d%-]+) %d+x(%d+)")
		local ends = (tonumber(top) or 999) + (tonumber(high) or 999)
		if ends > 512 then
			error(`{case.name}: {case.last} ends at {ends} in a window 520 high`)
		end
		app:set_state(case.name, case.off)
		app:frames(60)
	end
end)
