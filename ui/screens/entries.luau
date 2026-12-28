-- The ways to the pages that are of nobody's in particular: genres, news,
-- charts, and the listener's own listening. What is new stands in the top
-- bar, one more on Home with the rest in a menu beside it, and all of them
-- in the View menu (app.luau).

local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local nav = require("./nav")

export type Entry = { id: string, label: string, icon: string, uri: string }

local M = {}

M.BROWSE = { id = "browse", label = "Browse all", icon = "compass", uri = "spotify:browse" } :: Entry

M.NEWS = { id = "whats-new", label = "What's New", icon = "bell", uri = "spotify:whats-new" } :: Entry

M.ALL = {
	M.NEWS,
	{ id = "recents", label = "Recently played", icon = "clock", uri = "spotify:recents" },
	M.BROWSE,
	{ id = "new-songs", label = "New songs", icon = "note", uri = "spotify:new-songs" },
	{ id = "podcast-charts", label = "Podcast charts", icon = "podcast", uri = "spotify:podcastcharts" },
	{ id = "concerts", label = "Concerts near you", icon = "calendar", uri = "spotify:concerts" },
	{ id = "top", label = "Your top artists and songs", icon = "heart", uri = "spotify:top" },
	{ id = "stats", label = "Your listening", icon = "chart", uri = "spotify:stats" },
	{ id = "episodes", label = "Your Episodes", icon = "library", uri = "spotify:episodes" },
} :: { Entry }

-- Which stands beside the menu, and where its groups end.
local OUT, LINES = 2, { [6] = true }

function M.button(entry: Entry, size: number?): Node
	return IconButton {
		id = `entry-{entry.id}`,
		icon = entry.icon,
		label = entry.label,
		size = size or 36,
		glyph = 20,
		color = function()
			return if nav.current:get() == entry.uri then "$text.primary" else "$text.secondary"
		end,
		on_click = function()
			nav.open(entry.uri)
		end,
	}
end

M.view = ui.component(function(): Node
	local open = ui.use_state(false)
	return ui.row { shrink = 0, gap = 2, items = "center", M.button(M.ALL[OUT]), Menu.menu {
		open = open,
		label = "More pages",
		w = 244,
		anchor = IconButton {
			id = "entry-more",
			icon = "more",
			label = "More pages",
			size = 36,
			glyph = 20,
			on_click = function()
				open:set(not open:peek())
			end,
		},
		lines = function()
			local out: { Node } = {}
			for i = OUT + 1, #M.ALL do
				local entry = M.ALL[i]
				table.insert(out, MenuItem {
					label = entry.label,
					icon = entry.icon,
					on_click = function()
						nav.open(entry.uri)
					end,
				})
				if LINES[i] then
					table.insert(out, Menu.line())
				end
			end
			return out
		end,
	} }
end)

return M
