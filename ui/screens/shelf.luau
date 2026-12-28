-- A shelf: cards side by side under a heading. It scrolls sideways with the
-- trackpad, or by its arrows, which come up under the pointer.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local card = require("./card")
local motion = require("../ds/motion")
local nav = require("./nav")
local show_all = require("./show_all")
local skeleton = require("../ds/skeleton")

local M = {}

local HEAD = 40
M.HEIGHT = HEAD + card.HEIGHT

-- How far each shelf was scrolled, for when its page comes back.
local places: { [string]: number } = {}

function M.heading(read: string | () -> string): Node
	return ui.text {
		read :: any,
		literal = true,
		heading = 2,
		min_w = 0,
		grow = 1,
		basis = 0,
		truncate = true,
		align = "left",
		text_size = "$type.20",
		weight = 700,
		letter_spacing = -0.3,
	}
end

function M.heading_row(text: string): Node
	return ui.row { w_full = true, h = 28, items = "center", M.heading(text) }
end

export type Props = {
	id: string,
	-- What its place is kept under: a shelf of another page has its own.
	place: string?,
	title: () -> string,
	items: any,
	-- The address of all of it, or what else shows all of it.
	more: (() -> string?)?,
	show: (() -> ())?,
	-- Whether more can be asked for, and what asks, as its last cards near.
	rest: (() -> boolean)?,
	on_end: (() -> ())?,
	-- Set in line with what stands beside it on the page.
	inset: number,
}

-- What shows all of a shelf, if anything does.
local function all_of(shelf: Props): (() -> ())?
	if shelf.show then
		return shelf.show
	end
	local uri = if shelf.more then shelf.more() else nil
	return if uri
		then function()
			nav.open(uri)
		end
		else nil
end

-- The heading leads to all of the shelf too, when there is more of it.
local function title(shelf: Props): Node
	local function more(): boolean
		return all_of(shelf) ~= nil
	end
	return ui.row {
		grow = 1,
		basis = 0,
		min_w = 0,
		ui.text {
			shelf.title :: any,
			literal = true,
			heading = 2,
			min_w = 0,
			shrink = 1,
			truncate = true,
			align = "left",
			text_size = "$type.20",
			weight = 700,
			letter_spacing = -0.3,
			cursor = function()
				return if more() then "pointer" else "default"
			end,
			on_click = function()
				local go = all_of(shelf)
				if go then
					go()
				end
			end,
		},
	}
end

-- "Show all" at the end of its heading.
local ALL = 66

local Cards = ui.component(function(props: { shelf: Props, over: State<boolean> }): Node
	local shelf = props.shelf
	local place = `{shelf.place or ""}#{shelf.id}`
	local view: any = ui.ref()
	local at = ui.use_state(places[place] or 0)
	local range = ui.use_state(0)
	local moving: any = nil
	local function measure()
		local node = view:peek()
		local info = if node then node:scroll_info() else nil
		if info then
			range:set(info.range)
		end
	end
	ui.on_cleanup(function()
		if moving then
			moving:cancel()
		end
		places[place] = at:peek()
	end)
	local function step(way: number)
		local node = view:peek()
		if not node then
			return
		end
		measure()
		-- As many whole cards as show, so that none is cut at the start.
		local cards = math.max(1, math.floor((node.width - 2 * shelf.inset) / card.WIDTH))
		local to = math.clamp((math.round(at:peek() / card.WIDTH) + way * cards) * card.WIDTH, 0, range:peek())
		if moving then
			moving:cancel()
		end
		moving = anime.animate(at, { value = to, duration = motion.ms(420), ease = motion.OUT })
	end
	local function arrow(way: number, icon: string, label: string): Node
		return IconButton {
			icon = icon,
			label = label,
			tooltip = false,
			size = 30,
			glyph = 17,
			tone = "quiet",
			focusable = false,
			disabled = function()
				return if way < 0 then at:get() <= 1 else at:get() >= range:get() - 1
			end,
			on_click = function()
				step(way)
			end,
		}
	end
	ui.effect(function()
		if props.over:get() then
			measure()
		end
	end)
	-- More is asked for a screen before its end.
	local rest, on_end = shelf.rest, shelf.on_end
	if rest and on_end then
		local rested = ui.debounced(at, 80, { every = true })
		local asked = -1
		ui.effect(function()
			local x, count = rested:get(), #shelf.items:get()
			if rest() and x > 0 and count ~= asked then
				measure()
				local node = view:peek()
				if node and x > range:peek() - node.width then
					asked = count
					on_end()
				end
			end
		end)
	end
	return ui.overlay {
		w_full = true,
		ui.scroll_x {
			ref = view,
			offset = at,
			w_full = true,
			scroll_padding = shelf.inset,
			on_resize = measure,
			ui.each(shelf.items, function(item: B.Card, _index: any, live: State<any>)
				return card.view(item, live)
			end, {
				direction = "row",
				px = shelf.inset - card.PAD,
				key = function(item: B.Card)
					return item.id
				end,
			}),
		},
		ui.row {
			absolute = true,
			right = function()
				return shelf.inset + (if all_of(shelf) then ALL else 0)
			end,
			top = -HEAD + 4,
			gap = 6,
			opacity = ui.tween(
				ui.computed(function(): boolean
					return props.over:get() and range:get() > 0
				end),
				{ from = 0, to = 1, duration = motion.BASE }
			),
			pointer_events = function()
				return if props.over:get() and range:get() > 0 then "auto" else "none"
			end,
			arrow(-1, "chevron-left", "Back along the shelf"),
			arrow(1, "chevron", "Further along the shelf"),
		},
	}
end)

-- Its cards are made as it nears the view, so a page of many shelves opens
-- at once. Its height is there from the start.
M.Shelf = ui.component(function(shelf: Props): Node
	local near, over = ui.use_state(false), ui.use_state(false)
	return ui.column {
		id = shelf.id,
		w_full = true,
		h = M.HEIGHT,
		shrink = 0,
		visible_margin = 240,
		on_visible = function(seen)
			if seen then
				near:set(true)
			end
		end,
		on_hover = function(inside)
			over:set(inside)
		end,
		ui.row { w_full = true, h = HEAD, px = shelf.inset, items = "start", title(shelf), ui.div { w = 80, shrink = 0 }, ui.show(function()
			return all_of(shelf) ~= nil
		end, function()
			return ui.div {
				pt = 6,
				shrink = 0,
				show_all(shelf.title, function()
					local go = all_of(shelf)
					if go then
						go()
					end
				end),
			}
		end) },
		ui.show(near, function()
			return Cards { shelf = shelf, over = over }
		end),
	}
end)

function M.bones(inset: number, round: boolean?): Node
	local cards: any = { w_full = true, overflow = "hidden", px = inset - card.PAD }
	for i = 1, 8 do
		cards[i] = card.bones(round)
	end
	return ui.column {
		w_full = true,
		h = M.HEIGHT,
		shrink = 0,
		overflow = "hidden",
		opacity = skeleton.breath(),
		ui.row { h = HEAD, px = inset, pt = 6, skeleton.bar { w = 170, h = 14 } },
		ui.row(cards),
	}
end

return M
