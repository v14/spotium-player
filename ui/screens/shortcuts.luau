-- The keys that do things without a menu: one letter for what one does
-- often, the page's own keys, the mouse's side buttons, and the sheet that
-- lists them all. The palette (palette.luau) offers the same commands.

local B = require("../bridge")
local Menu = require("../ds/menu")
local arrange = require("./arrange")
local clock = require("./clock")
local columns = require("./columns")
local dialogs = require("./dialogs")
local drag = require("./drag")
local full = require("./full")
local library = require("./library")
local library_view = require("./library_view")
local many = require("./many")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local picker = require("./picker")
local scrollbar = require("../ds/scrollbar")
local selection = require("./selection")
local settings = require("./settings/state")
local shuffling = require("./shuffle")
local volume = require("./volume")

local M = {}

M.sheet = ui.state("shortcuts-open", false)
M.palette = ui.state("palette-open", false)

local JUMP = 10000

local function song(): B.Player?
	return B.player:peek()
end

-- What one can do -----------------------------------------------------------

local function like()
	local p = song()
	if p and p.dj == nil and not p.uri:find("^spotify:episode:") then
		B.send("like", { uri = p.uri, on = not p.liked })
	end
end

local function shuffle()
	local p = song()
	if p and not p.is_dj then
		shuffling.step()
	end
end

local AFTER = { off = "all", all = "one", one = "off" }
local function repeats()
	local p = song()
	if p and not p.is_dj then
		B.send("repeat", { mode = AFTER[p["repeat"]] or "all" })
	end
end

local function jump(by: number)
	local p = song()
	if p and p.dj == nil then
		clock.seek(math.clamp(clock.ms() + by, 0, clock.length:peek()))
	end
end

local function lyrics()
	if nav.lyrics:peek() or song() then
		full.toggle("lyrics")
	end
end

export type Command = {
	id: string,
	title: string,
	icon: string,
	group: string,
	-- As the sheet shows them.
	keys: { string },
	run: () -> (),
	-- The letter that does it, on its own.
	letter: string?,
	-- Whether it can be done now; not given, it always can.
	when: (() -> boolean)?,
}

local function plays(): boolean
	return song() ~= nil
end

local function shows(): () -> boolean
	return function()
		return B.library:peek() ~= nil or library.more:peek()
	end
end

M.commands = {
	{ id = "play", title = "Play or pause", icon = "play", group = "Playback", keys = { "Space" }, when = plays, run = function()
		B.send("toggle")
	end },
	{ id = "next", title = "Next song", icon = "next", group = "Playback", keys = { "⌘→" }, when = plays, run = function()
		B.send("next")
	end },
	{ id = "previous", title = "Previous song", icon = "previous", group = "Playback", keys = { "⌘←" }, when = plays, run = function()
		B.send("previous")
	end },
	{ id = "later", title = "Ten seconds on", icon = "chevron", group = "Playback", keys = { "⇧→" }, when = plays, run = function()
		jump(JUMP)
	end },
	{ id = "earlier", title = "Ten seconds back", icon = "chevron-left", group = "Playback", keys = { "⇧←" }, when = plays, run = function()
		jump(-JUMP)
	end },
	{ id = "like", title = "Like this song, or take it back", icon = "heart", group = "Playback", keys = { "B" }, letter = "b", when = plays, run = like },
	{ id = "shuffle", title = "Shuffle", icon = "shuffle", group = "Playback", keys = { "S" }, letter = "s", when = plays, run = shuffle },
	{ id = "repeat", title = "Repeat", icon = "repeat", group = "Playback", keys = { "R" }, letter = "r", when = plays, run = repeats },
	{ id = "mute", title = "Mute", icon = "volume-off", group = "Playback", keys = { "M" }, letter = "m", when = plays, run = volume.mute },

	{ id = "find", title = "Find anything", icon = "search", group = "Go to", keys = { "⌘K" }, run = function()
		M.palette:set(true)
	end },
	{ id = "search", title = "Search Spotify", icon = "search", group = "Go to", keys = { "/" }, letter = "/", run = nav.search },
	{ id = "filter", title = "Search in this page", icon = "search", group = "Go to", keys = { "⌘F" }, run = nav.find, when = function()
		return nav.is_page(nav.current:peek())
	end },
	{ id = "home", title = "Home", icon = "home", group = "Go to", keys = { "⇧⌘H" }, run = nav.home },
	{ id = "liked", title = "Liked Songs", icon = "heart-solid", group = "Go to", keys = { "⌘L" }, run = function()
		nav.open(B.LIKED)
	end },
	{ id = "local-files", title = "Local Files", icon = "folder-note", group = "Go to", keys = {}, run = function()
		nav.open(B.LOCAL)
	end },
	{ id = "albums", title = "All albums", icon = "disc", group = "Go to", keys = {}, when = shows(), run = function()
		library_view.open("albums")
	end },
	{ id = "artists", title = "All artists", icon = "person", group = "Go to", keys = {}, when = shows(), run = function()
		library_view.open("artists")
	end },
	{ id = "shows", title = "All podcasts", icon = "podcast", group = "Go to", keys = {}, when = shows(), run = function()
		library_view.open("shows")
	end },
	{ id = "back", title = "Back", icon = "chevron-left", group = "Go to", keys = { "⌘[" }, run = function()
		M.back()
	end },
	{ id = "forward", title = "Forward", icon = "chevron", group = "Go to", keys = { "⌘]" }, run = nav.forward },

	{ id = "queue", title = "Queue", icon = "next_up", group = "Window", keys = { "Q" }, letter = "q", run = function()
		full.toggle("queue")
	end },
	{ id = "lyrics", title = "Lyrics", icon = "lyrics", group = "Window", keys = { "L" }, letter = "l", when = plays, run = lyrics },
	{ id = "full-lyrics", title = "Full screen lyrics", icon = "lyrics", group = "Window", keys = { "F" }, letter = "f", when = plays, run = full.words },
	{ id = "full", title = "Full screen player", icon = "full-screen", group = "Window", keys = { "⇧⌘F" }, when = plays, run = function()
		nav.full:set(not nav.full:peek())
	end },
	{ id = "mini", title = "Mini player", icon = "mini", group = "Window", keys = { "⇧⌘M" }, when = function()
		return plays() and now.sound:peek()
	end, run = function()
		B.send("mini_player", { on = not B.mini:peek() })
	end },
	{ id = "now", title = "Now Playing", icon = "aside", group = "Window", keys = { "⇧⌘N" }, run = function()
		nav.full:set(false)
		panes.toggle_aside("now")
	end },
	{ id = "library", title = "Fold or open Your Library", icon = "library", group = "Window", keys = { "⇧⌘L" }, run = panes.toggle_library },
	{ id = "compact", title = "Compact song rows, on or off", icon = "lines", group = "Window", keys = {}, run = function()
		B.send("look", { compact = not columns.is_compact() })
	end },
	{ id = "settings", title = "Settings", icon = "gear", group = "Window", keys = { "⌘," }, run = function()
		settings.show()
	end },
	{ id = "sheet", title = "Keyboard shortcuts", icon = "keyboard", group = "Window", keys = { "?" }, letter = "?", run = function()
		M.sheet:set(true)
	end },
} :: { Command }

local letters: { [string]: Command } = {}
for _, one in M.commands do
	if one.letter then
		letters[one.letter] = one
	end
end

-- The keys --------------------------------------------------------------

-- Something lies over the window and has the keys.
local function busy(): boolean
	return M.sheet:peek()
		or M.palette:peek()
		or dialogs.is_open()
		or picker.is_open()
		or B.duplicate:peek() ~= nil
end

-- Goes back, or closes what lies over the page.
function M.back()
	if nav.full:peek() then
		nav.full:set(false)
	else
		nav.back()
	end
end

-- A key nothing else took; true when it did something.
function M.key(e: any): boolean?
	if e.editing or busy() or B.session:peek().status ~= "ready" then
		return nil
	end
	local key = e.key
	-- What lies under Settings is not to be changed from there.
	local covered = nav.settings:peek()
	-- The rows that are chosen, wherever the focus went since.
	local list = if covered then nil else selection.current()
	local chosen = if list and list.count() > 0 and not nav.library:peek() then list.key else nil
	if e.cmd and not (e.shift or e.alt or e.ctrl) then
		if covered then
			return nil
		elseif key == "v" then
			return many.paste()
		elseif key == "a" and list then
			list.all()
			return true
		end
		return if chosen then chosen(e) else nil
	elseif e.cmd or e.ctrl then
		return nil
	elseif e.alt then
		if key == "ArrowLeft" then
			M.back()
			return true
		elseif key == "ArrowRight" then
			nav.forward()
			return true
		end
		return nil
	elseif e.shift and (key == "ArrowLeft" or key == "ArrowRight") then
		if plays() then
			jump(if key == "ArrowLeft" then -JUMP else JUMP)
			return true
		end
		return nil
	elseif key == "Escape" and nav.library:peek() then
		nav.library_back()
		return true
	elseif not covered and (key == "PageUp" or key == "PageDown" or key == "Home" or key == "End") then
		return drag.page(if nav.library:peek() then arrange.LIST else "page", key)
	end
	if chosen and chosen(e) then
		return true
	end
	local one = if #key == 1 then letters[key:lower()] else nil
	-- Held down, a letter counts once.
	if not one or (e.shift and key ~= "?") then
		return nil
	end
	if not e["repeat"] and (one.when == nil or one.when()) then
		one.run()
	end
	return true
end

-- The mouse's side buttons.
function M.mouse(e: any): boolean?
	if e.button == 4 then
		M.back()
		return true
	elseif e.button == 5 then
		nav.forward()
		return true
	end
	return nil
end

-- The sheet -------------------------------------------------------------

local SONGS: { { title: string, keys: { string } } } = {
	{ title = "Choose more songs", keys = { "⇧↑", "⇧↓" } },
	{ title = "Choose all", keys = { "⌘A" } },
	{ title = "Play", keys = { "↩" } },
	{ title = "Play next", keys = { "⇧N" } },
	{ title = "Add to queue", keys = { "⇧Q" } },
	{ title = "Copy, cut, paste", keys = { "⌘C", "⌘X", "⌘V" } },
	{ title = "Remove from the playlist", keys = { "⌫" } },
	{ title = "Up and down a page", keys = { "⇞", "⇟" } },
	{ title = "To the top or the end", keys = { "↖", "↘" } },
}

function M.keys(keys: { string }): Node
	local out: any = { gap = 4, shrink = 0, items = "center", aria_hidden = true }
	for i, key in keys do
		out[i] = ui.row {
			h = 22,
			min_w = 22,
			px = 6,
			items = "center",
			justify = "center",
			rounded = 6,
			bg = "$app.quiet",
			ui.text { key, literal = true, text_size = "$type.12", weight = 500, color = "$text.secondary" },
		}
	end
	return ui.row(out)
end

local function group(name: string, list: { { title: string, keys: { string } } }): Node
	local out: any = {
		w_full = true,
		ui.text { name, heading = 3, pb = 6, text_size = "$type.12", weight = 600, color = "$text.secondary" },
	}
	for _, one in list do
		if #one.keys > 0 then
			table.insert(out, ui.row {
				label = `{one.title}: {table.concat(one.keys, ", ")}`,
				role = "listitem",
				w_full = true,
				h = 28,
				gap = 12,
				items = "center",
				ui.text {
					one.title,
					grow = 1,
					basis = 0,
					min_w = 0,
					truncate = true,
					align = "left",
					text_size = "$type.13.5",
				},
				M.keys(one.keys),
			})
		end
	end
	return ui.column(out)
end

local function of(name: string): Node
	local list = {}
	for _, one in M.commands do
		if one.group == name then
			table.insert(list, one)
		end
	end
	return group(name, list :: any)
end

function M.view(): Node
	return ui.modal {
		open = M.sheet,
		label = "Keyboard shortcuts",
		w = 700,
		p = 24,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = function()
			return ui.column {
				id = "shortcuts",
				w_full = true,
				gap = 20,
				ui.text { "Keyboard shortcuts", heading = 2, text_size = "$type.18", weight = 700, letter_spacing = -0.2 },
				ui.scroll {
					w_full = true,
					max_h = function()
						return Menu.room(540, 92)
					end,
					scrollbar = scrollbar(),
					overscroll = "contain",
					ui.row {
						w_full = true,
						gap = 40,
						items = "start",
						ui.column { grow = 1, basis = 0, min_w = 0, gap = 24, of("Playback"), of("Window") },
						ui.column { grow = 1, basis = 0, min_w = 0, gap = 24, group("Songs in a list", SONGS), of("Go to") },
					},
				},
			}
		end,
	}
end

return M
