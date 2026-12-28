-- The player, docked along the window's foot. It is there before anything
-- plays, its controls off, so nothing moves when the first song starts.

local B = require("../bridge")
local BarGlass = require("../ds/bar_glass")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local IconButton = require("../ds/icon_button")
local controls = require("./controls")
local backdrop = require("./backdrop")
local devices = require("./devices")
local dj = require("./dj")
local jam = require("./jam")
local like = require("./like")
local lyrics = require("./lyrics")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local picker = require("./picker")
local smart = require("./smart")
local playing = require("./playing")
local progress = require("./position_bar")
local sleep = require("./sleep")
local speed = require("./speed")
local volume = require("./volume")

local M = {}

M.HEIGHT = 72
local PAD_LEFT, PAD_RIGHT, GAP = 10, 14, 12

local function read(): B.Player?
	return B.player:get()
end

local idle, mode = now.idle, controls.mode

-- The song ---------------------------------------------------------------

local function song(): Node
	return ui.show(function()
		return read() ~= nil
	end, function()
		return playing.cover { size = 52, rounded = 8 }
	end)
end

-- As wide whatever the words are, so nothing beside them moves from song to
-- song.
local function text(): Node
	return ui.column {
		grow = 1,
		basis = 0,
		min_w = 0,
		max_w = 260,
		h = 38,
		justify = "center",
		gap = 2,
		items = "start",
		dj.or_song {
			id = "dj",
			loud = true,
			song = function()
				return ui.column {
					w_full = true,
					gap = 2,
					items = "start",
					playing.title { id = "now-title", size = 13 },
					playing.artists { id = "now-artists", size = 12 },
				}
			end,
		},
	}
end

-- The controls -------------------------------------------------------------

-- The same room at both ends, so that play stands in the middle.
local function end_of(node: Node?, there: (() -> boolean)?): Node
	return ui.row {
		w = 44,
		shrink = 0,
		hidden = function()
			return not now.sound:get()
		end,
		if node and there then ui.show(there, node) else nil,
	}
end

local function transport(): Node
	return controls.row {
		before = end_of(speed { name = "speed" }, function()
			return now.episode:get()
		end),
		after = end_of(),
	}
end

-- What fits ---------------------------------------------------------------

type Name = "mini" | "jam" | "sleep" | "full" | "now" | "add"
-- What Spotify has elsewhere first: so they go into the menu when the bar gets narrow.
local ORDER: { Name } = { "jam", "mini", "sleep", "now", "full" }
-- A button with its gap, and what never goes: lyrics, queue, devices, mute.
local ONE = 33
local ALWAYS = 4 * ONE
-- The volume's bar: beside its button, as long as it gets, what the buttons
-- leave it, and in the narrowest window.
local SPACE, LONG, LEAST, SHORT = volume.SPACE, 92, 60, 32
-- What the song's end needs to have the plus as well: cover, name, heart.
local NAMED = 290

local function song_uri(): string?
	local p = read()
	return if p then p.uri else nil
end

local function there(name: Name): boolean
	if name == "mini" or name == "sleep" then
		return now.sound:get()
	elseif name == "jam" then
		return B.jam:get() ~= nil or jam.can()
	end
	return true
end

-- What a button takes: the timer's as much as its time needs, so that the
-- bar is the same with a timer and without.
local function takes(name: Name): number
	return if name == "sleep" then sleep.WIDTH + 1 else ONE
end

-- What the song, the controls and the buttons share.
local function whole(): number
	return ui.window.size:get().width - 16 - 2 * GAP - PAD_LEFT - PAD_RIGHT
end

-- The controls take 1.4 of 3.4 parts, and give of it down to this before a
-- button has to go.
local CLOSE = 380

local function middle_most(): number
	return whole() * 1.4 / 3.4
end

local function middle_least(): number
	return math.min(middle_most(), CLOSE)
end

-- The buttons that have no room, in the menu's order, and what the others
-- need. The buttons go before the volume, which stays at every width.
type Fit = { out: { Name }, need: number }
local fit = ui.computed(function(): Fit
	local has, need = (whole() - middle_least()) / 2, ALWAYS + SPACE + LEAST
	for _, name in ORDER do
		need += if there(name) then takes(name) else 0
	end
	local out: { Name } = {}
	if need > has then
		-- The menu's own button.
		need += ONE
		for _, name in ORDER do
			if need <= has then
				break
			elseif there(name) then
				table.insert(out, 1, name)
				need -= takes(name)
			end
		end
	end
	return { out = out, need = need }
end)

local middle = ui.computed(function(): number
	return math.floor(math.clamp(whole() - 2 * fit:get().need, middle_least(), middle_most()))
end)

-- The bar's end, and its start.
local function room(): number
	return (whole() - middle:get()) / 2
end

local folded = ui.computed(function(): { Name }
	local out = table.clone(fit:get().out)
	if room() < NAMED + (if dj.plays:get() then ONE else 0) and song_uri() then
		table.insert(out, 1, "add" :: Name)
	end
	return out
end)

-- The volume's bar takes what the buttons leave.
local long = ui.computed(function(): number
	local need, out = ALWAYS + SPACE, folded:get()
	for _, name in ORDER do
		need += if there(name) and table.find(out, name) == nil then takes(name) else 0
	end
	need += if #out > 0 then ONE else 0
	return math.clamp(math.floor(room() - need), SHORT, LONG)
end)

local function fits(name: Name): () -> boolean
	return function()
		return there(name) and table.find(folded:get(), name) == nil
	end
end

-- Opened from the menu too, while its button has no room.
local sleep_open = ui.state("sleep-open", false)

local function toggle_mini()
	B.send("mini_player", { on = not B.mini:peek() })
end

local FOLDED: { [Name]: { label: string, icon: string, on: () -> boolean, act: () -> () } } = {
	add = {
		label = "Add to playlists",
		icon = "add-circle",
		on = function()
			return false
		end,
		act = function()
			local uri = song_uri()
			if uri then
				picker.open { uris = { uri } }
			end
		end,
	},
	now = {
		label = "Now Playing",
		icon = "aside",
		on = function()
			return panes.shows("now")
		end,
		act = function()
			panes.toggle_aside("now")
		end,
	},
	full = {
		label = "Full screen player",
		icon = "full-screen",
		on = function()
			return nav.full:get()
		end,
		act = function()
			nav.full:set(true)
		end,
	},
	jam = {
		label = "Jam",
		icon = "jam",
		on = function()
			return B.jam:get() ~= nil
		end,
		act = jam.open,
	},
	sleep = {
		label = "Sleep timer",
		icon = "moon",
		on = function()
			return B.sleep:get() ~= nil
		end,
		act = function()
			sleep_open:set(true)
		end,
	},
	mini = {
		label = "Mini player",
		icon = "mini",
		on = function()
			return B.mini:get()
		end,
		act = toggle_mini,
	},
}

-- The menu of what has no room beside it.
local More = ui.component(function(): Node
	local open = ui.use_state(false)
	return ui.show(function()
		return #folded:get() > 0
	end, function()
		return Menu.menu {
			open = open,
			label = "More of the player",
			placement = { side = "top", align = "end", offset = 14 },
			anchor = IconButton {
				id = "player-more",
				icon = "more",
				label = "More of the player",
				size = 32,
				glyph = 18,
				-- Lit for what is on inside, as the button itself would be.
				color = function()
					for _, name in folded:get() do
						if FOLDED[name].on() then
							return "$accent"
						end
					end
					return "$text.secondary"
				end,
				on_click = function()
					open:set(not open:peek())
				end,
			},
			lines = function()
				local out: { Node } = {}
				for i, name in folded:peek() do
					local one = FOLDED[name]
					local off = idle() and name ~= "jam"
					out[i] = MenuItem {
						label = one.label,
						icon = one.icon,
						checked = if one.on() then true else nil,
						on_click = function()
							open:set(false)
							if not off then
								one.act()
							end
						end,
					}
				end
				return out
			end,
		}
	end)
end)

-- What opens a pane of its own hangs it from its button, so folded the button
-- stays, unseen and without room.
local function hangs(name: Name, width: () -> number, button: Node): Node
	local fit = fits(name)
	return ui.row {
		shrink = 0,
		justify = "end",
		w = function()
			return if fit() then width() else 0
		end,
		invisible = function()
			return not fit()
		end,
		button,
	}
end

-- The pane --------------------------------------------------------------

local function pane(id: string, icon: string, name: string, what: panes.Aside): Node
	return mode {
		id = id,
		icon = function()
			return icon
		end,
		label = function()
			return if panes.shows(what) then `Close {name}` else `Open {name}`
		end,
		on = function()
			return panes.shows(what)
		end,
		act = function()
			panes.toggle_aside(what)
		end,
	}
end

-- The lyrics open where they were last: over the page, or beside it.
local function words(): Node
	return mode {
		id = "open-lyrics",
		icon = function()
			return if now.episode:get() then "transcript" else "lyrics"
		end,
		label = function()
			local name = if now.episode:get() then "transcript" else "lyrics"
			return if lyrics.shows() then `Close the {name}` else `Open the {name}`
		end,
		on = lyrics.shows,
		act = lyrics.toggle,
	}
end

local function windows(): Node
	return ui.row {
		shrink = 0,
		items = "center",
		ui.show(fits("mini"), function()
			return IconButton {
				id = "open-mini",
				icon = "mini",
				label = function()
					return if B.mini:get() then "Close the mini player" else "Open the mini player"
				end,
				size = 32,
				glyph = 18,
				pressed = function()
					return B.mini:get()
				end,
				color = function()
					return if B.mini:get() then "$accent" else "$text.secondary"
				end,
				disabled = idle,
				on_click = toggle_mini,
			}
		end),
		ui.show(fits("full"), function()
			return IconButton {
				id = "open-full",
				icon = "full-screen",
				label = "Full screen player",
				size = 32,
				glyph = 17,
				disabled = idle,
				on_click = function()
					nav.full:set(true)
				end,
			}
		end),
	}
end

-- What the DJ says, over the player, unless Now Playing or its own page shows it.
function M.said(): Node
	return dj.words {
		id = "dj-words",
		there = function()
			return not panes.shows("now") and not dj.in_view()
		end,
	}
end

M.view = ui.component(function(): Node
	return BarGlass {
		id = "player",
		wash = backdrop.bars,
		role = "group",
		label = "Player",
		w_full = true,
		shrink = 0,
		radius = 12,
		container = true,
		ui.row {
			w_full = true,
			h = M.HEIGHT,
			pl = PAD_LEFT,
			pr = PAD_RIGHT,
			gap = GAP,
			items = "center",
			ui.row {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 12,
				items = "center",
				song(),
				text(),
				ui.row {
					shrink = 0,
					gap = 2,
					items = "center",
					like { id = "like" },
					dj.button("dj-next"),
					ui.show(fits("add"), function()
						return picker.button("add-to-playlist", song_uri)
					end),
					-- Its room stays from song to song while Smart Shuffle is on.
					ui.row {
						w = 28,
						shrink = 0,
						hidden = function()
							local mixed = B.mixed:get()
							return mixed == nil or #mixed == 0
						end,
						smart.mark(),
					},
				},
			},
			ui.column {
				w = function()
					return middle:get()
				end,
				shrink = 0,
				min_w = 290,
				max_w = 620,
				gap = 1,
				items = "center",
				transport(),
				progress { name = "position" },
			},
			ui.row {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 1,
				items = "center",
				justify = "end",
				ui.show(fits("now"), function()
					return pane("open-now", "aside", "Now Playing", "now")
				end),
				words(),
				pane("open-queue", "next_up", "the queue", "queue"),
				hangs("sleep", sleep.width, sleep.button { name = "sleep", open = sleep_open, tight = true }),
				hangs("jam", function()
					return 32
				end, jam.button {}),
				More {},
				devices.button {},
				volume.View {
					w = function()
						return long:get()
					end,
				},
				windows(),
			},
		},
		devices.strip(),
	}
end)

return M
