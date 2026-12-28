-- The demo's answers to the actions of Settings and of themes: it keeps what
-- it is told, for as long as it runs.

local B = require("../bridge")

local M = {}

type Later = (ms: number, run: () -> ()) -> () -> ()
type Notice = (text: string, tone: "info" | "error") -> ()

local HZ = { 31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000 }
local PRESETS: { [string]: { number } } = {
	Flat = { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 },
	["Bass Booster"] = { 6, 5, 4, 2.5, 1, 0, 0, 0, 0, 0 },
	["Late night"] = { 3, 2, 1, 0, 1, 2, 2, 1, -1, -2 },
	Vocal = { -2, -2, -1, 1, 3, 4, 3, 2, 0, -1 },
}

local function bands(of: { number }): { { hz: number, db: number } }
	local out = {}
	for i, hz in HZ do
		out[i] = { hz = hz, db = of[i] }
	end
	return out
end

local function settings(): B.Settings
	return {
		quality = "high",
		normalise = true,
		crossfade = 4,
		mix = true,
		mono = false,
		balance = 0,
		sing_along = false,
		speed = 1,
		equalizer = {
			on = true,
			preamp = -2,
			bands = bands(PRESETS["Bass Booster"]),
			preset = "Bass Booster",
			presets = { "Late night", "Flat", "Bass Booster", "Vocal" },
			own = { "Late night" },
		},
		output = "",
		autoplay = true,
		fewer_repeats = true,
		cache = true,
		cache_limit_mb = 4096,
		cache_clearing = false,
		start_with_mac = false,
		menu_bar = true,
		notify = false,
		spotify_links = false,
		shortcuts = {
			{ id = "toggle", label = "Play or pause", keys = "cmd+alt+space" },
			{ id = "next", label = "Next song", keys = "cmd+alt+right" },
			{ id = "previous", label = "Previous song", keys = "cmd+alt+left", problem = "Another app holds it." },
			{ id = "volume_up", label = "Volume up" },
			{ id = "volume_down", label = "Volume down" },
			{ id = "like", label = "Like the song" },
			{ id = "show", label = "Show Spotium" },
		},
		proxy = { mode = "off", host = "", port = "", username = "", has_password = false, applying = false },
	}
end

local PINE: B.OwnTheme = {
	id = "own:pine",
	file = "pine.json",
	name = "Pine",
	dark = { background = "#101914", text = "#e6efe9", accent = "#5fd39a" },
	light = { background = "#ffffff", text = "#18211c", accent = "#0a7a4b" },
}
local DUSK: B.OwnTheme = {
	id = "own:dusk",
	file = "dusk.json",
	name = "Dusk Harbour",
	from = "Harbour Themes",
	dark = { background = "#1b1a2b", text = "#dcd9f2", accent = "#f0a36b", muted = "#9a96b8", shell = "#131220" },
}

local function change(changes: any)
	local now = B.settings:peek()
	if now then
		local to: any = table.clone(now)
		for name, value in changes do
			to[name] = value
		end
		B.settings:set(to)
	end
end

local function change_equalizer(changes: any)
	local now = B.settings:peek()
	if now then
		local to: any = table.clone(now.equalizer)
		for name, value in changes do
			to[name] = value
		end
		change { equalizer = to }
	end
end

local function change_themes(changes: any)
	local to: any = table.clone(B.themes:peek() or { own = {}, broken = {} })
	for name, value in changes do
		to[name] = value
	end
	B.themes:set(to)
end

local function change_look(changes: any)
	local to: any = table.clone(B.look:peek())
	for name, value in changes do
		to[name] = value
	end
	B.look:set(to)
end

local function without(list: { any }, gone: (any) -> boolean): { any }
	local out = {}
	for _, one in list do
		if not gone(one) then
			table.insert(out, one)
		end
	end
	return out
end

function M.answers(later: Later, notice: Notice): { [string]: (arg: any) -> () }
	local saves = 0
	return {
		look = change_look,
		settings_shown = function(arg)
			if arg.on then
				later(300, function()
					change {
						outputs = { { id = "speakers", name = "MacBook Pro Speakers" }, { id = "headphones", name = "Studio Headphones" } },
						cache_used = 1_370_000_000,
					}
				end)
			end
		end,
		equalizer = function(arg)
			local now = B.settings:peek()
			if now == nil then
				return
			end
			local to: any = {}
			if arg.on ~= nil then
				to.on = arg.on
			end
			if arg.preamp then
				to.preamp = arg.preamp
			end
			if arg.band then
				to.bands = table.clone(now.equalizer.bands)
				to.bands[arg.band] = { hz = HZ[arg.band], db = arg.db }
			end
			change_equalizer(to)
			if arg.band then
				local plain: any = table.clone(B.settings:peek() :: any)
				plain.equalizer = table.clone(plain.equalizer)
				plain.equalizer.preset = nil
				B.settings:set(plain)
			elseif arg.preset and PRESETS[arg.preset] then
				change_equalizer { preset = arg.preset, bands = bands(PRESETS[arg.preset]) }
			end
		end,
		equalizer_save = function(arg)
			local now = B.settings:peek()
			if now == nil then
				return
			end
			local of = {}
			for i, band in now.equalizer.bands do
				of[i] = band.db
			end
			PRESETS[arg.name] = of
			local function same(name)
				return name == arg.name
			end
			local presets, own = without(now.equalizer.presets, same), without(now.equalizer.own, same)
			table.insert(presets, 1, arg.name)
			table.insert(own, 1, arg.name)
			change_equalizer { preset = arg.name, presets = presets, own = own }
		end,
		equalizer_delete = function(arg)
			local now = B.settings:peek()
			if now then
				local function same(name)
					return name == arg.name
				end
				change_equalizer { presets = without(now.equalizer.presets, same), own = without(now.equalizer.own, same), preset = "Flat" }
			end
		end,
		local_files = function(arg)
			change { local_files = if arg.on then "/Users/robin/Music" else "" }
		end,
		cache_clear = function()
			change { cache_clearing = true }
			later(900, function()
				change { cache_clearing = false, cache_used = 0 }
			end)
		end,
		proxy = function(arg)
			local now = B.settings:peek()
			if now then
				local to: any = table.clone(now.proxy)
				to.mode = arg.mode
				to.host, to.port, to.username = arg.host or to.host, arg.port or to.port, arg.username or to.username
				to.has_password = if arg.password then arg.password ~= "" else to.has_password
				to.applying = true
				to.problem = nil
				change { proxy = to }
				later(700, function()
					local done: any = table.clone(to)
					done.applying = false
					done.problem = if to.host == "nowhere" then "Nothing answers at nowhere." else nil
					change { proxy = done }
				end)
			end
		end,
		shortcut = function(arg)
			local now = B.settings:peek()
			if now then
				local to: { any } = table.clone(now.shortcuts)
				for i, one in to do
					if one.id == arg.id then
						to[i] = { id = one.id, label = one.label, keys = arg.keys }
					end
				end
				change { shortcuts = to }
			end
		end,
		fonts_wanted = function()
			later(200, function()
				B.fonts:set { "Avenir Next", "Georgia", "Helvetica Neue", "Menlo", "New York", "Verdana" }
			end)
		end,
		themes_folder = function()
			notice("The demo has no themes folder", "info")
		end,
		theme_save = function(arg)
			saves += 1
			local themes = B.themes:peek() or { own = {}, broken = {} } :: B.Themes
			local id = arg.id or `own:demo-{saves}`
			local own: { any } = table.clone(themes.own)
			local theme = { id = id, file = `{(id :: string):sub(5)}.json`, name = arg.name, dark = arg.dark, light = arg.light }
			local at = nil
			for i, one in own do
				if one.id == id then
					at = i
				end
			end
			own[at or #own + 1] = theme
			ui.batch(function()
				change_themes { own = own, saved = { id = id, stamp = saves } }
				if arg.wear then
					change_look {
						dark = if arg.dark and arg.wear ~= "light" then id else B.look:peek().dark,
						light = if arg.light and arg.wear ~= "dark" then id else B.look:peek().light,
					}
				end
			end)
		end,
		theme_rename = function(arg)
			local own: { any } = table.clone((B.themes:peek() :: B.Themes).own)
			for i, one in own do
				if one.id == arg.id then
					own[i] = table.clone(one)
					own[i].name = arg.name
				end
			end
			change_themes { own = own }
		end,
		theme_remove = function(arg)
			ui.batch(function()
				local look = B.look:peek()
				change_look {
					dark = if look.dark == arg.id then "spotium" else look.dark,
					light = if look.light == arg.id then "spotium" else look.light,
				}
				change_themes {
					own = without((B.themes:peek() :: B.Themes).own, function(one)
						return one.id == arg.id
					end),
				}
			end)
		end,
		theme_import = function()
			change_themes { import = { busy = true, added = {}, failed = {} } }
			later(600, function()
				local own: { any } = without((B.themes:peek() :: B.Themes).own, function(one)
					return one.id == DUSK.id
				end)
				table.insert(own, DUSK)
				change_themes {
					own = own,
					import = {
						busy = false,
						added = { { id = DUSK.id, name = DUSK.name } },
						failed = { { file = "harbour-old.json", problem = "Line 12: a comma or a bracket is missing." } },
					},
				}
			end)
		end,
		theme_import_seen = function()
			local to: any = table.clone(B.themes:peek() :: any)
			to.import = nil
			B.themes:set(to)
		end,
	}
end

function M.start()
	B.settings:set(settings())
	B.version:set("0.1.0")
	B.spotify_app:set { installed = true, on = false, status = "off" }
	B.themes:set { own = { PINE }, broken = { { file = "half.json", problem = '"dark.accent" is “blue”, which is no colour. Write it like "#1ed760".' } } }
end

return M
