-- A card: a cover with its name under it, and a play button that comes up
-- under the pointer. Every shelf and grid is made of these.

local B = require("../bridge")
local Cover = require("../ds/cover")
local IconButton = require("../ds/icon_button")
local menus = require("./menus")
local motion = require("../ds/motion")
local now = require("./now")
local open = require("./open")
local press = require("./press")
local progress = require("./progress")
local skeleton = require("../ds/skeleton")

local M = {}

M.WIDTH, M.PAD = 172, 10
-- Its cover, the space under it, and up to two lines of its title and one of
-- what goes below.
M.HEIGHT = M.WIDTH + 58

local PLAY = 44

local ICONS: { [string]: string } = {
	artist = "person",
	person = "person",
	show = "podcast",
	episode = "podcast",
	album = "disc",
	genre = "compass",
	concert = "calendar",
	venue = "map-pin",
	link = "out",
}

-- The button at a cover's corner: there under the pointer, and while what it
-- plays is playing.
function M.play_button(read: () -> { uri: string, kind: string, name: string }, over: State<boolean>, size: number?): Node
	local up = ui.computed(function(): boolean
		return over:get() or (now.playing:get() and now.is(read().uri))
	end)
	local function going(): boolean
		return now.playing:get() and now.is(read().uri)
	end
	return ui.div {
		opacity = ui.tween(up, { from = 0, to = 1, duration = motion.BASE }),
		y = ui.tween(up, { from = if motion.reduced_now() then 0 else 6, to = 0, duration = motion.BASE, ease = motion.OUT }),
		pointer_events = function()
			return if up:get() then "auto" else "none"
		end,
		rounded = (size or PLAY) / 2,
		shadow = "$shadow.md",
		IconButton {
			icon = function()
				return if going() then "pause" else "play"
			end,
			label = function()
				local it = read()
				return if going() then `Pause {it.name}` else `Play {it.name}`
			end,
			tone = "primary",
			size = size or PLAY,
			glyph = math.round((size or PLAY) * 0.45),
			focusable = false,
			on_click = function()
				local it = read()
				open.play(it.uri, it.kind)
			end,
		},
	}
end

-- What stands under its name. A concert leads with when it is.
local function under(card: B.Card): string
	local subtitle, detail = card.subtitle or "", card.detail or ""
	if subtitle == "" or detail == "" then
		return subtitle .. detail
	end
	return if card.kind == "concert" then `{detail} · {subtitle}` else `{subtitle} · {detail}`
end

-- `fluid` cards take the width of their place in a grid.
function M.view(card: B.Card, live: State<any>, fluid: boolean?): Node
	local over = ui.use_state(false)
	local art = ui.ref()
	local function read(): B.Card
		return live:get()
	end
	local function go()
		open.card(live:peek(), art:peek())
	end
	return ui.column {
		role = "button",
		label = function()
			local it = read()
			local more = under(it)
			local words = if more ~= "" then `{it.title}, {more}` else it.title
			return if it.fresh then `New, {words}` else words
		end,
		focusable = true,
		focus_on_press = false,
		w = if fluid then nil else M.WIDTH,
		min_w = 0,
		shrink = 0,
		p = M.PAD,
		gap = 10,
		rounded = 10,
		hover = { bg = "$hover" },
		on_hover = function(inside)
			over:set(inside)
		end,
		on_click = go,
		on_key = press(go),
		context_menu_style = menus.style,
		context_menu = function()
			return menus.card(live:peek())
		end,
		ui.overlay {
			w_full = true,
			ui.div {
				ref = art,
				w_full = true,
				Cover {
					src = function()
						return read().image
					end,
					size = M.WIDTH - 2 * M.PAD,
					fluid = true,
					rounded = if card.round then 200 else 7,
					icon = ICONS[card.kind],
					own = card.kind,
					shadow = "$shadow.sm",
				},
			},
			if open.plays(card)
				then ui.div {
					absolute = true,
					right = 6,
					bottom = 6,
					M.play_button(function()
						local it = read()
						return { uri = it.uri, kind = it.kind, name = it.title }
					end, over),
				}
				else nil,
			-- Out since the listener last looked.
			ui.show(function()
				return read().fresh == true
			end, function()
				return ui.div {
					absolute = true,
					left = 8,
					top = 8,
					w = 10,
					h = 10,
					rounded = 5,
					bg = "$accent",
					shadow = "$shadow.sm",
					aria_hidden = true,
				}
			end),
			if card.kind == "episode"
				then ui.div { absolute = true, left = 8, right = 8, bottom = 6, progress.view(read, "100%") }
				else nil,
		},
		ui.column {
			w_full = true,
			gap = 2,
			ui.text {
				function()
					return read().title
				end,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.14",
				weight = 600,
				line_height = "$line.19",
				color = function()
					return if now.is(read().uri) then "$accent" else "$text.primary"
				end,
			},
			ui.text {
				function()
					return under(read())
				end,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.12.5",
				line_height = "$line.17",
				color = "$text.secondary",
			},
		},
	}
end

function M.bones(round: boolean?): Node
	local size = M.WIDTH - 2 * M.PAD
	return ui.column {
		w = M.WIDTH,
		shrink = 0,
		p = M.PAD,
		gap = 14,
		skeleton.bar { w = size, h = size, rounded = if round then size / 2 else 7 },
		skeleton.bar { w = size * 0.7, h = 10 },
		skeleton.bar { w = size * 0.45, h = 8 },
	}
end

local COLUMNS: any = {
	{ max_width = 1100, style = { cols = 5 } },
	{ max_width = 860, style = { cols = 4 } },
	{ max_width = 640, style = { cols = 3 } },
	{ max_width = 440, style = { cols = 2 } },
}

-- Where a grid will be.
function M.grid_bones(count: number, round: boolean?): Node
	local out: any = { grid = true, cols = 6, gap = 4, w_full = true, opacity = skeleton.breath(), queries = COLUMNS }
	for i = 1, count do
		out[i] = ui.column {
			min_w = 0,
			p = M.PAD,
			gap = 14,
			ui.div { w_full = true, aspect = 1, rounded = if round then 200 else 7, bg = "$app.well" },
			skeleton.bar { w = "70%", h = 10 },
			skeleton.bar { w = "45%", h = 8 },
		}
	end
	return ui.div(out)
end

-- Cards side by side, as many as the page has room for.
function M.grid(read: any, id: string?): Node
	return ui.each(read, function(card: B.Card, _index: any, live: State<any>)
		return M.view(card, live, true)
	end, {
		id = id,
		grid = true,
		cols = 6,
		gap = 4,
		w_full = true,
		queries = COLUMNS,
		key = function(card: B.Card)
			return card.id
		end,
	})
end

return M
