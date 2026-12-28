-- Settings: getting there and away, finding one, and what each control asks
-- of the app. The demo answers as the app does; where only the asking
-- matters the actions are written down instead.

local function demo(w: number?): any
	local app: any = mount("demo.luau")
	app:resize(w or 1280, 820)
	app:frames(60)
	return app
end

local function settings(app: any, page: string?)
	app:command("settings")
	app:frames(30)
	if page then
		app:click(`#settings-{page}`)
		app:frames(30)
	end
end

local LOOK = {
	follow = "dark", light = "spotium", dark = "spotium", accent = "theme", accent_everywhere = false, glass = true, reduce_motion = false,
	tint = true, size = 1, compact = false, font = "", text_size = 13, lyrics_font = "", lyrics_size = 32, lyrics_width = 0,
}

-- Before anything the app sends is there but the look and the themes.
local function bare(): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("look", LOOK)
	app:set_state("themes", { own = {}, broken = {} })
	app:frames(20)
	return app
end

local function last(app: any, name: string): any
	local sent = app:state("sent")
	for i = #sent, 1, -1 do
		if sent[i].name == name then
			return sent[i].arg
		end
	end
	return nil
end

local function wear(app: any, changes: any)
	local look: any = table.clone(app:state("look") :: any)
	for name, value in pairs(changes) do
		look[name] = value
	end
	app:set_state("look", look)
	app:frames(2)
end

-- One setting, brought to the top by the field that finds them.
local function find(app: any, words: string)
	app:fill("#settings-find", words)
	app:frames(30)
end

local function says(app: any, words: string): boolean
	return app:has(`~"{words}"`)
end

-- A line of an open menu, one to choose or one that does something.
local function menu_item(app: any, line: string): string
	local choice = `role:menuitemradio "{line}"`
	return if app:has(choice) then choice else `role:menuitem "{line}"`
end

-- A menu's line, once its menu is open.
local function choose(app: any, id: string, line: string)
	app:click(id)
	app:frames(20)
	app:click(menu_item(app, line))
	app:frames(20)
end

test("Settings open from the menu and with the keyboard, and Escape leaves", function()
	local app = demo()
	app:click("#account")
	app:frames(20)
	app:click(menu_item(app, "Settings"))
	app:frames(30)
	expect(app:has("#settings-pages")).to_be(true)
	-- What is under them is not to be reached.
	app:key("Escape")
	app:frames(30)
	expect(app:has("#settings-pages")).to_be(false)
	settings(app)
	expect(app:has("#settings-pages")).to_be(true)
	app:command("settings")
	app:frames(30)
	expect(app:has("#settings-pages")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("Settings are there before one signs in", function()
	local app = bare()
	app:click("#open-settings")
	app:frames(30)
	expect(app:has("#mode-dark")).to_be(true)
	-- Nothing has said what the others are, so they are not offered.
	expect(app:tree("#settings-sound")).to_contain("hidden")
	expect(app:has("#settings-themes")).to_be(true)
	expect(last(app, "themes_shown").on).to_be(true)
	app:click("#settings-close")
	app:frames(30)
	expect(app:has("#settings-pages")).to_be(false)
	expect(last(app, "themes_shown").on).to_be(false)
end)

test("every page of Settings draws, wide and narrow", function()
	for _, width in { 1280, 860 } do
		local app = demo(width)
		settings(app)
		for _, page in { "appearance", "themes", "sound", "playing", "storage", "mac", "network", "about" } do
			app:click(`#settings-{page}`)
			app:frames(40)
			expect(app:error()).to_be_nil()
			expect(app:state("settings-page")).to_be(page)
		end
	end
end)

test("the field finds a setting on any page, to use right there", function()
	local app = demo()
	settings(app)
	app:fill("#settings-find", "mono")
	app:frames(30)
	expect(app:has("#mono")).to_be(true)
	expect(app:has("#equalizer")).to_be(false)
	app:click("#mono")
	app:frames(20)
	expect(app:state("settings").mono).to_be(true)
	for word: string, id: string in {
		mode = "mode-system", ["dark theme"] = "theme-dark", ["accent throughout"] = "accent-everywhere", ["frosted"] = "frosted-glass",
		["reduce motion"] = "reduce-motion", ["interface font"] = "interface-font", ["interface text"] = "text-size", ["lyrics font"] = "lyrics-font",
		["lyrics text"] = "lyrics-size", ["lyrics width"] = "lyrics-width", ["accent colour"] = "accent-green", import = "theme-import-found",
		zoom = "interface-size", compact = "compact-rows", proxy = "proxy-mode", crossfade = "crossfade", tint = "cover-tint",
	} :: { [string]: string } do
		app:fill("#settings-find", word)
		app:frames(30)
		expect(`{word} {app:has("#" .. id)}`).to_be(`{word} true`)
	end
	app:fill("#settings-find", "zzz")
	app:frames(30)
	expect(says(app, "No such setting")).to_be(true)
	app:key("Escape")
	app:frames(30)
	expect(app:has("#settings-found")).to_be(false)
	expect(app:has("#settings-pages")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("nothing under Settings is changed from there", function()
	local app = demo()
	settings(app)
	app:set_state("lyrics-open", true)
	app:frames(30)
	-- The lyrics take their place.
	expect(app:has("#settings-pages")).to_be(false)
	settings(app)
	expect(app:has("#settings-pages")).to_be(true)
	expect(app:state("lyrics-open")).to_be(false)
	local rows = app:state("rows")
	app:key("cmd+a")
	app:key("Backspace")
	app:frames(30)
	expect(#app:state("rows")).to_be(#rows)
	expect(app:error()).to_be_nil()
end)

test("the mode, and the themes for it", function()
	local app = demo()
	settings(app)
	app:click("#mode-system")
	app:frames(20)
	expect(app:state("look").follow).to_be("system")
	expect(app:tree("#row-theme-light")).never.to_contain("hidden")
	app:click("#mode-dark")
	app:frames(20)
	expect(app:tree("#row-theme-light")).to_contain("hidden")
	choose(app, "#theme-one", "Night Owl")
	expect(app:state("look").dark).to_be("night-owl")
	expect(app:text("#theme-one")).to_contain("Night Owl")
	-- From one to the next with the arrows.
	app:click("#mode-dark")
	app:key("ArrowLeft")
	app:frames(20)
	expect(app:has("#mode-light")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a theme with dark colours only is offered for dark only", function()
	local app = bare()
	app:set_state("themes", {
		own = { { id = "own:deep", file = "deep.json", name = "Deep", dark = { background = "#101010", text = "#eeeeee", accent = "#88aaff" } } },
		broken = {},
	})
	wear(app, { follow = "system" })
	app:click("#open-settings")
	app:frames(30)
	app:click("#theme-light")
	app:frames(20)
	expect(app:has(menu_item(app, "Spotium"))).to_be(true)
	expect(app:has(menu_item(app, "Deep"))).to_be(false)
	app:key("Escape")
	app:frames(20)
	app:click("#theme-dark")
	app:frames(20)
	expect(app:has(menu_item(app, "Deep"))).to_be(true)
	expect(app:has('"Yours"')).to_be(true)
	app:scroll('role:menuitemradio "Spotium"', 4000)
	app:frames(20)
	app:click(menu_item(app, "Deep"))
	expect(last(app, "look")).to_equal({ dark = "own:deep" })
end)

test("each choice of Appearance asks for just what it changes", function()
	local app = bare()
	app:click("#open-settings")
	app:frames(30)
	for id, change in {
		["mode-light"] = { follow = "light" },
		["accent-green"] = { accent = "green" },
		["accent-everywhere"] = { accent_everywhere = true },
		["cover-tint"] = { tint = false },
		["compact-rows"] = { compact = true },
		["frosted-glass"] = { glass = false },
		["reduce-motion"] = { reduce_motion = true },
	} :: { [string]: any } do
		app:fill("#settings-find", if id:find("^mode") then "mode" elseif id == "accent-green" then "accent colour" else (id:gsub("-", " "):gsub("cover tint", "tint"):gsub("accent everywhere", "throughout")))
		app:frames(30)
		app:click(`#{id}`)
		expect(last(app, "look")).to_equal(change)
	end
	expect(app:error()).to_be_nil()
end)

test("a font is found and chosen, and one that is gone stays listed", function()
	local app = bare()
	app:click("#open-settings")
	app:frames(30)
	app:fill("#settings-find", "interface font")
	app:frames(30)
	app:click("#interface-font")
	app:frames(20)
	local asked = false
	for _, one in app:state("sent") do
		asked = asked or one.name == "fonts_wanted"
	end
	expect(asked).to_be(true)
	app:set_state("fonts", { "Avenir Next", "Georgia", "Menlo" })
	app:frames(10)
	-- What one types lights the first that is left.
	app:click("#interface-font-find")
	app:key("ArrowDown")
	app:key("ArrowDown")
	app:fill("#interface-font-find", "geo")
	app:frames(10)
	app:key("Enter")
	app:frames(20)
	expect(last(app, "look")).to_equal({ font = "Georgia" })
	wear(app, { font = "Lost Sans" })
	expect(app:text("#interface-font")).to_contain("Lost Sans (not installed)")
end)

test("moves are off at once where one has turned them off", function()
	local app = demo()
	settings(app)
	app:fill("#settings-find", "reduce motion")
	app:frames(30)
	app:click("#reduce-motion")
	app:frames(30)
	expect(app:has("#reduce-motion")).to_be(true)
	expect(app:state("interface-still")).to_be(false)
	app:click("#settings-close")
	app:frames(30)
	expect(app:state("interface-still")).to_be(true)
	expect(app:has("#account")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a shortcut is recorded, needs a key to hold, and is cleared", function()
	local app = demo()
	settings(app)
	find(app, "like the song")
	app:click("#shortcut-like")
	app:frames(5)
	app:key("l")
	app:frames(5)
	expect(app:text("#shortcut-like")).to_contain("Add")
	app:key("cmd+shift+l")
	app:frames(10)
	expect(app:text("#shortcut-like")).to_contain("⇧⌘L")
	expect(app:state("settings").shortcuts[6].keys).to_be("cmd+shift+l")
	app:click("#shortcut-like-clear")
	app:frames(10)
	expect(app:text("#shortcut-like")).to_contain("Not set")
	-- Escape stops the recording, not Settings.
	app:click("#shortcut-like")
	app:key("Escape")
	app:frames(30)
	expect(app:has("#settings-pages")).to_be(true)
	app:fill("#settings-find", "")
	app:click("#settings-mac")
	app:frames(30)
	expect(says(app, "Another app holds it.")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the equalizer's presets, and a band by itself", function()
	local app = demo()
	settings(app)
	find(app, "equalizer")
	choose(app, "#equalizer-preset", "Vocal")
	expect(app:state("settings").equalizer.preset).to_be("Vocal")
	expect(app:error()).to_be_nil()
	app:click("#equalizer")
	app:frames(20)
	expect(app:state("settings").equalizer.on).to_be(false)
	find(app, "sing along")
	app:click("#sing-along")
	app:frames(5)
	expect(app:state("settings").sing_along).to_be(true)
	expect(says(app, "pproximate")).to_be(true)
end)

test("a proxy is sent once it is whole", function()
	local app = demo()
	settings(app, "network")
	choose(app, "#proxy-mode", "HTTP")
	expect(app:state("settings").proxy.mode).to_be("off")
	expect(app:tree("#proxy-save")).to_contain("disabled")
	app:fill("#proxy-host", "nowhere")
	app:fill("#proxy-port", "8080")
	app:frames(5)
	app:click("#proxy-save")
	app:frames(5)
	expect(app:state("settings").proxy.applying).to_be(true)
	app:frames(80)
	expect(says(app, "Nothing answers at nowhere.")).to_be(true)
	expect(app:state("settings").proxy.has_password).to_be(false)
	choose(app, "#proxy-mode", "SOCKS5")
	app:fill("#proxy-host", "proxy.example.com")
	app:fill("#proxy-port", "1080")
	app:fill("#proxy-password", "secret")
	app:frames(5)
	app:click("#proxy-save")
	app:frames(80)
	expect(app:state("settings").proxy.has_password).to_be(true)
end)

-- Themes ----------------------------------------------------------------------

test("the themes are found, sorted and worn", function()
	local app = demo()
	settings(app, "themes")
	expect(says(app, "half.json")).to_be(true)
	app:fill("#themes-find", "night")
	app:frames(20)
	expect(app:has("#theme-night-owl")).to_be(true)
	expect(app:has("#theme-spotium")).to_be(false)
	app:click('#theme-night-owl >> "Use"')
	app:frames(20)
	expect(app:state("look").dark).to_be("night-owl")
	expect(app:has('#theme-night-owl >> ~"In use"')).to_be(true)
	app:fill("#themes-find", "")
	app:frames(5)
	app:click('#themes-tab >> "Yours"')
	app:frames(20)
	expect(app:has("#theme-night-owl")).to_be(false)
	expect(app:has("#theme-own:pine") or app:text("#themes-list"):find("Pine") ~= nil).to_be(true)
	expect(app:error()).to_be_nil()
end)

local function row(id: string): any
	return `#theme-{id} >> ~"More for"`
end

test("a theme is used for one half, renamed and removed", function()
	local app = demo()
	settings(app, "themes")
	app:click('#themes-tab >> "Yours"')
	app:frames(20)
	choose(app, row("own:pine"), "Use only for light")
	expect(app:state("look").light).to_be("own:pine")
	expect(app:state("look").dark == "own:pine").to_be(false)
	choose(app, row("own:pine"), "Rename…")
	app:fill("#ask-name", "Fir")
	app:key("Enter")
	app:frames(20)
	expect(app:state("themes").own[1].name).to_be("Fir")
	choose(app, row("own:pine"), "Remove…")
	expect(#app:state("themes").own).to_be(1)
	app:click("#ask-yes")
	app:frames(20)
	expect(#app:state("themes").own).to_be(0)
	expect(app:state("look").light).to_be("spotium")
	expect(app:has("#themes-none")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("themes come in from VS Code, and what failed is named", function()
	local app = demo()
	settings(app, "themes")
	app:write_file("harbour.json", "{}")
	app:pick { "harbour.json" }
	choose(app, "#theme-import", "Theme file…")
	app:frames(60)
	expect(says(app, "Added Dusk Harbour.")).to_be(true)
	expect(says(app, "harbour-old.json: Line 12")).to_be(true)
	app:click("#themes-import-use")
	app:frames(20)
	expect(app:state("look").dark).to_be("own:dusk")
	expect(app:has("#themes-import")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("a theme is made: worn while one makes it, corrected, and saved", function()
	local app = demo()
	app:set_state("look", LOOK)
	settings(app, "themes")
	app:click("#theme-new")
	app:frames(30)
	expect(app:state("theme-draft") == nil).to_be(false)
	expect(app:has("#theme-changed")).to_be(false)
	-- Text no one could read on its background.
	app:click("#colour-text-open")
	app:frames(10)
	app:fill("#colour-text-code", "#303030")
	app:key("Enter")
	app:frames(10)
	expect(app:state("theme-draft").palette.text).to_be("#303030")
	expect(app:has("#theme-changed")).to_be(true)
	expect(app:has('#theme-changed >> ~"Text"')).to_be(true)
	-- Cancelled, nothing of it is left.
	app:click("#theme-cancel")
	app:frames(30)
	expect(app:state("theme-draft")).to_be_nil()
	expect(app:state("look").dark).to_be("spotium")
	expect(#app:state("themes").own).to_be(1)

	app:click("#theme-new")
	app:frames(30)
	app:fill("#theme-name", "Mine")
	app:frames(5)
	app:click("#theme-save")
	app:frames(30)
	expect(app:state("theme-draft")).to_be_nil()
	local own = app:state("themes").own
	expect(own[#own].name).to_be("Mine")
	expect(app:state("look").dark).to_be(own[#own].id)
	expect(app:has("#themes-list")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("hundreds of themes scroll without a slow frame", function()
	local app = bare()
	local own = {}
	for i = 1, 200 do
		own[i] = {
			id = `own:t{i}`, file = `t{i}.json`, name = `Theme {i}`,
			dark = { background = string.format("#10%02x20", i), text = "#eeeeee", accent = "#88aaff" },
			light = { background = "#ffffff", text = "#111111", accent = "#224488" },
		}
	end
	app:set_state("themes", { own = own, broken = {} })
	app:click("#open-settings")
	app:frames(30)
	app:click("#settings-themes")
	app:frames(30)
	local slow, all = 0, 0
	for _ = 1, 40 do
		app:scroll("#themes-list", 400)
		local at = os.clock()
		app:frames(1)
		local took = os.clock() - at
		all += took
		slow = math.max(slow, took)
	end
	print(string.format("200 themes: %.1f ms a frame, %.1f at most", all / 40 * 1000, slow * 1000))
	expect(all / 40 < 0.016).to_be(true)
	expect(app:error()).to_be_nil()
end)

-- A song that plays, with its lyrics there, over the page.
local function sung(): any
	local app = bare()
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", {})
	app:set_state("page", {
		uri = "spotify:playlist:a", kind = "playlist", title = "Morning", total = 0, duration_ms = 0, loading = false, filter = "", sort = "custom", descending = false,
	})
	app:set_state("player", {
		uri = "spotify:track:1", context = "spotify:playlist:a", name = "Song 1", artists = "Somebody", duration_ms = 61000, playing = false,
		waiting = false, shuffling = "off", smart = false, ["repeat"] = "off", liked = false, volume = 0.5, color = "#884422",
	})
	app:frames(60)
	app:command("lyrics")
	app:frames(30)
	app:set_state("lyrics", {
		uri = "spotify:track:1", status = "ready", synced = true, language = "es",
		lines = { { ms = 0, text = "First words", translation = "Primeras palabras" }, { ms = 4000, text = "" }, { ms = 40000, text = "Last words" } },
	})
	app:frames(60)
	return app
end

-- Where a node is: its width and height.
local function box(app: any, target: string): (number, number)
	local w, h = app:tree(target):match("%d+,%-?%d+ (%d+)x(%d+)")
	return tonumber(w) :: number, tonumber(h) :: number
end

test("the lyrics are as large and as wide as asked, wherever they show", function()
	local app = sung()
	local line, under, quiet = '#page-lines >> "First words"', '#page-lines >> "Primeras palabras"', '#page-lines >> "Music"'
	local w, h = box(app, line)
	expect(w > 500).to_be(true)
	expect(h).to_be(40)
	wear(app, { lyrics_size = 48, lyrics_font = "Menlo", lyrics_width = 480 })
	app:frames(30)
	w, h = box(app, line)
	expect(w).to_be(480)
	expect(h).to_be(60)
	expect(select(2, box(app, under))).to_be(36)
	expect(select(2, box(app, quiet))).to_be(74)
	-- Small ones stay large enough to read.
	wear(app, { lyrics_size = 20, lyrics_width = 0 })
	app:frames(30)
	expect(select(2, box(app, line))).to_be(25)
	expect(select(2, box(app, under))).to_be(17)
	app:click("#lyrics-beside")
	app:frames(40)
	expect(select(2, box(app, '#pane-lines >> "Primeras palabras"'))).to_be(17)
	wear(app, { lyrics_size = 32 })
	app:frames(30)
	expect(select(2, box(app, '#pane-lines >> "First words"'))).to_be(26)
	app:key("f")
	app:frames(60)
	wear(app, { lyrics_size = 48 })
	app:frames(30)
	expect(select(2, box(app, '#full-lines >> "First words"')) >= 50).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the covers' colour stays out of the lyrics when it is off", function()
	local app = sung()
	expect(app:state("wash")).to_be("#884422")
	wear(app, { tint = false })
	app:wait("#nothing", { timeout_ms = 600 })
	expect(app:state("wash")).to_be_nil()
	wear(app, { tint = true })
	app:frames(30)
	expect(app:state("wash")).to_be("#884422")
end)

test("Settings show from the full screen player", function()
	local app = sung()
	app:key("f")
	app:frames(60)
	expect(app:has("#full")).to_be(true)
	app:command("settings")
	app:frames(60)
	expect(app:has("#full")).to_be(false)
	expect(app:has("#settings-pages")).to_be(true)
	app:key("Escape")
	app:frames(30)
	expect(app:has("#settings-pages")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("each control's track lies in the control", function()
	local app = demo()
	app:set_state("look", LOOK)
	local function place(target: string): (number, number, number, number)
		local x, y, w, h = app:tree(target):split("\n")[1]:match(" (%-?%d+),(%-?%d+) (%d+)x(%d+)")
		return tonumber(x) :: number, tonumber(y) :: number, tonumber(w) :: number, tonumber(h) :: number
	end
	local function within(id: string, target: string?)
		local x, y, w, h = place(target or id)
		local a, b, c, d = place(`{id}-track`)
		if c == 0 or a < x - 1 or b < y - 1 or a + c > x + w + 1 or b + d > y + h + 1 then
			error(`{id} at {x},{y} {w}x{h} has its track at {a},{b} {c}x{d}`)
		end
	end
	settings(app, "sound")
	within("#equalizer")
	for band = 1, 10 do
		within(`#equalizer-{band}`, `role:slider #equalizer-{band}`)
	end
	app:click("#settings-themes")
	app:frames(30)
	app:click("#theme-new")
	app:frames(30)
	app:click("#colour-text-open")
	app:frames(20)
	for _, one in { "hue", "strength", "light" } do
		within(`#colour-text-{one}`)
	end
end)
