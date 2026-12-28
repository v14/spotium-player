-- Spotium's window. It draws what the app shares (docs/bridge.md) and asks
-- for the rest; nothing here is made up. `demo.luau` is the same window
-- with invented songs.

require("./ds/theme")

local B = require("./bridge")
local dialogs = require("./screens/dialogs")
local entries = require("./screens/entries")
local full = require("./screens/full")
local library = require("./screens/library")
local menus = require("./screens/menus")
local nav = require("./screens/nav")
local Notice = require("./screens/notice")
local over = require("./screens/over")
local palette = require("./screens/palette")
local panes = require("./screens/panes")
local settings = require("./screens/settings/view")
local shell = require("./screens/shell")
local shortcuts = require("./screens/shortcuts")
local sign_in = require("./screens/sign_in")
local motion = require("./ds/motion")
require("./screens/mini")

local function playback(id: string, title: string, key: string?, act: () -> ())
	ui.command {
		id = id,
		title = title,
		menu = "Playback",
		key = key,
		run = function()
			if B.player:peek() then
				act()
			end
		end,
	}
end

playback("play-pause", "Play or pause", nil, function()
	B.send("toggle")
end)
playback("next-song", "Next song", "cmd+right", function()
	B.send("next")
end)
playback("previous-song", "Previous song", "cmd+left", function()
	B.send("previous")
end)

local function louder(id: string, title: string, key: string, by: number)
	playback(id, title, key, function()
		local p = B.player:peek()
		if p then
			B.send("volume", { value = math.clamp(p.volume + by, 0, 1) })
		end
	end)
end
louder("volume-up", "Volume up", "cmd+up", 0.1)
louder("volume-down", "Volume down", "cmd+down", -0.1)

local function go(id: string, title: string, menu: string, key: string?, act: () -> ())
	ui.command {
		id = id,
		title = title,
		menu = menu,
		key = key,
		run = function()
			if B.session:peek().status == "ready" then
				act()
			end
		end,
	}
end

go("filter-songs", "Search in this page", "Edit", "cmd+f", nav.find)
go("search", "Search Spotify", "Edit", nil, nav.search)
-- What opens over the window (screens/palette.luau, screens/shortcuts.luau).
go("find-anything", "Find anything", "Edit", "cmd+k", palette.open)
go("shortcuts", "Keyboard shortcuts", "View", "cmd+/", function()
	shortcuts.sheet:set(not shortcuts.sheet:peek())
end)
go("liked-songs", "Liked Songs", "View", "cmd+l", function()
	nav.open(B.LIKED)
end)
go("new-playlist", "New playlist", "File", "cmd+n", function()
	if library.more:peek() then
		dialogs.create()
	end
end)
go("refresh", "Refresh", "View", "cmd+r", menus.refresh)
go("home", "Home", "View", "cmd+shift+h", nav.home)
go("back", "Back", "View", "cmd+[", shortcuts.back)
go("forward", "Forward", "View", "cmd+]", nav.forward)
go("fold-library", "Fold or open Your Library", "View", "cmd+shift+l", panes.toggle_library)
go("now-playing", "Now Playing", "View", "cmd+shift+n", function()
	nav.full:set(false)
	panes.toggle_aside("now")
end)
go("queue", "Queue", "View", "cmd+shift+u", function()
	full.toggle("queue")
end)
go("lyrics", "Lyrics", "View", "cmd+shift+y", function()
	if nav.lyrics:peek() or B.player:peek() then
		full.toggle("lyrics")
	end
end)

-- Pages of nobody's in particular (screens/entries.luau).
for _, entry in entries.ALL do
	ui.command {
		id = `open-{entry.id}`,
		title = entry.label,
		menu = "View",
		run = function()
			if B.session:peek().status == "ready" then
				nav.open(entry.uri)
			end
		end,
	}
end
-- players
playback("full-screen-player", "Full screen player", "cmd+shift+f", function()
	nav.full:set(not nav.full:peek())
end)
playback("mini-player", "Mini player", "cmd+shift+m", function()
	B.send("mini_player", { on = not B.mini:peek() })
end)
-- Before signing in as well: it may take a proxy to get there.
ui.command { id = "settings", title = "Settings", menu = "View", key = "cmd+,", run = settings.toggle }

return ui.overlay {
	id = "root",
	w_full = true,
	h_full = true,
	color = "$text.primary",
	bg = "$background",
	-- Space plays and pauses, unless one is typing. Escape closes what lies
	-- over the page.
	on_key = function(e)
		full.wake()
		if e.key == "Escape" then
			if nav.full:peek() then
				nav.full:set(false)
				return true
			end
			if panes.place:peek() == "over" then
				panes.close_aside()
				return true
			elseif settings.escape() then
				return true
			elseif nav.lyrics:peek() then
				nav.lyrics:set(false)
				return true
			end
		end
		if e.key == " " and not (e.editing or e.cmd or e.ctrl or e.alt or e["repeat"]) and B.player:peek() then
			B.send("toggle")
			return true
		end
		return shortcuts.key(e)
	end,
	ui.presence(function()
		local what = if B.session:get().status == "ready" then "library" else "door"
		return if settings.still:get() then `{what}, still` else what
	end, function(what)
		if what:find("library", 1, true) then
			return shell()
		end
		-- What went wrong while signing in is said here as well.
		return ui.overlay {
			w_full = true,
			h_full = true,
			ui.div { w_full = true, h_full = true, invisible = settings.covers, sign_in() },
			settings.view { top = 44, sides = 8 },
			ui.div { absolute = true, right = 12, top = 9, settings.button() },
			ui.column { absolute = true, left = 12, right = 12, bottom = 16, pointer_events = "none", Notice {} },
		}
	end, {
		w_full = true,
		h_full = true,
		invisible = full.covers,
		enter = motion.fade_in(motion.SLOW),
		exit = motion.fade(0),
	}),
	full.view(),
	over(),
}
