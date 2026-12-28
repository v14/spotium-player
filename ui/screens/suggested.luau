-- Songs that would suit a playlist, under its own. They are asked for as its
-- end comes near, and one press puts a song in.

local B = require("../bridge")
local Icon = require("../ds/icon")
local columns = require("./columns")
local mine = require("./mine")
local shelf = require("./shelf")
local selection = require("./selection")
local song_row = require("./song_row")

-- How far above the end it asks.
local NEAR = 700
local FEW = 10

local list: song_row.List = {
	look = columns.look("found"),
	play = function(item)
		B.send("play_song", { uri = item.uri })
	end,
	is = function(item)
		local p = B.player:get()
		return p ~= nil and p.uri == item.uri
	end,
}

local function at_once(): number
	return 0
end

local function small(id: string?, words: string, name: string, icon: string?, act: () -> ()): Node
	return ui.row {
		id = id,
		role = "button",
		label = name,
		focusable = true,
		focus_on_press = false,
		h = 30,
		px = 14,
		gap = 7,
		shrink = 0,
		items = "center",
		rounded = 15,
		border = 1,
		border_color = "$border.strong",
		hover = { bg = "$hover" },
		active = { bg = "$pressed", scale = 0.97 },
		on_click = act,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				act()
				return true
			end
			return nil
		end,
		if icon then Icon { icon, size = 14, color = "$text.secondary" } else nil,
		ui.text { words, text_size = "$type.12.5", weight = 600 },
	}
end

return ui.component(function(props: { read: () -> B.Page, ready: () -> boolean }): Node
	local uri = props.read().uri
	local asked = false
	local function here(): B.Suggested?
		local all: B.Suggested? = B.suggested:get()
		return if all and all.uri == uri then all else nil
	end
	local songs = ui.computed(function(): { B.Row }
		local all = here()
		return if all then table.move(all.songs, 1, math.min(#all.songs, FEW), 1, {}) else {}
	end)
	local selected = selection.use(function()
		return songs:peek()
	end)
	-- It is there for one's own playlists alone, with nothing filtered.
	local fits = ui.computed(function(): boolean
		return props.ready() and mine.owns(uri) and B.account:get() ~= nil and props.read().filter == ""
	end)
	return ui.show(fits, function()
		return ui.column {
			w_full = true,
			ui.div {
				absolute = true,
				left = 0,
				top = -NEAR,
				w = 1,
				h = NEAR,
				pointer_events = "none",
				on_visible = function(visible)
					if visible and not asked then
						asked = true
						B.offer("suggested_shown")
					end
				end,
			},
			ui.show(function()
				local all = here()
				return all ~= nil and (all.loading or #all.songs > 0)
			end, function()
				return ui.column {
					id = "suggested",
					role = "group",
					label = "Recommended songs",
					w_full = true,
					pt = 34,
					ui.row {
						w_full = true,
						px = 24,
						pb = 10,
						gap = 12,
						items = "center",
						ui.column {
							grow = 1,
							basis = 0,
							min_w = 0,
							gap = 2,
							shelf.heading_row("Recommended"),
							ui.text { "Based on what is in this playlist", w_full = true, truncate = true, align = "left", text_size = "$type.12.5", color = "$text.secondary" },
						},
						small("suggested-refresh", "Refresh", "Other songs", "refresh", function()
							B.send("suggested_refresh")
						end),
					},
					ui.show(function()
						local all = here()
						return all ~= nil and all.loading
					end, function()
						local bones: any = { w_full = true, px = 16, label = "Loading", role = "status" }
						for i = 1, FEW do
							bones[i] = song_row.bones(list.look)
						end
						return ui.column(bones)
					end, function()
						return ui.each(songs, function(item: B.Row, _index: any, live: State<any>)
							return ui.row {
								w_full = true,
								pl = 16,
								pr = 24,
								gap = 10,
								items = "center",
								ui.div { grow = 1, basis = 0, min_w = 0, container = true, song_row.row(item, live, selected, at_once, list) },
								small(nil, "Add", `Add {item.name or "it"} to this playlist`, nil, function()
									B.send("suggested_add", { uri = item.uri })
								end),
							}
						end, { w_full = true, key = function(item: B.Row)
							return item.id
						end })
					end),
				}
			end),
		}
	end)
end)
