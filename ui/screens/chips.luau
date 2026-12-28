-- The chips over the songs, one at a time, in a line that opens for them. The highlight slides to the one
-- asked for at once; a ring turns on it until its songs are there.

local B = require("../bridge")
local Icon = require("../ds/icon")
local Spinner = require("../ds/spinner")
local chip_row = require("./chip_row")
local motion = require("../ds/motion")

local items = ui.computed(function(): { B.Chip }
	local chips = B.chips:get()
	return if chips then chips.items else {}
end)

local function chip(item: B.Chip): Node
	local function on(): boolean
		local chips = B.chips:get()
		return chips ~= nil and (chips.pending or chips.selected) == item.id
	end
	local function pending(): boolean
		local chips = B.chips:get()
		return chips ~= nil and chips.pending == item.id
	end
	local function press()
		-- It is asked for already.
		local chips = B.chips:peek()
		if chips == nil or chips.pending ~= item.id then
			B.send("chip", { id = item.id })
		end
	end
	return ui.overlay {
		id = `chip-{item.id}`,
		role = "button",
		label = item.label,
		pressed = on,
		focusable = true,
		focus_on_press = false,
		shrink = 0,
		h = 32,
		rounded = 16,
		bg = "$app.quiet",
		hover = { bg = "$app.quiet.hover" },
		active = { scale = 0.97 },
		on_click = press,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				press()
				return true
			end
			return nil
		end,
		ui.show(on, function()
			return ui.div {
				absolute = true,
				top = 0,
				left = 0,
				right = 0,
				bottom = 0,
				rounded = 16,
				bg = "$app.primary",
				layout_id = "chip",
				layout_duration = motion.ms(260),
				layout_ease = motion.OUT,
			}
		end),
		ui.row {
			h = 32,
			px = 14,
			items = "center",
			color = function()
				return if on() then "$app.primary.text" else "$text.primary"
			end,
			if item.icon == "video" then ui.div { mr = 7, Icon { "video", size = 15 } } else nil,
			ui.text { item.label, literal = true, text_size = "$type.13", weight = 500 },
			ui.div {
				h = 13,
				overflow = "hidden",
				w = ui.tween(ui.computed(pending), { from = 0, to = 20, duration = motion.ms(motion.BASE), ease = motion.OUT }),
				ui.show(pending, function()
					return ui.div { ml = 7, w = 13, shrink = 0, Spinner { size = 13 } }
				end),
			},
		},
	}
end

local M = {}

M.HEIGHT = 48

-- Pages that had chips: their line is there while they load again.
local had: { [string]: boolean } = {}

-- Whether `read`'s page has the line.
function M.open(read: () -> B.Page): State<boolean>
	return ui.computed(function(): boolean
		local page = read()
		local live = B.page:get()
		if live == nil or live.uri ~= page.uri then
			return had[page.uri] == true
		elseif page.loading then
			return had[page.uri] == true or #items:get() > 0
		end
		had[page.uri] = #items:get() > 0
		return had[page.uri]
	end)
end

function M.view(open: State<boolean>): Node
	return ui.div {
		relative = true,
		w_full = true,
		overflow = "hidden",
		h = ui.tween(open, { from = 0, to = M.HEIGHT, duration = motion.ms(motion.SLOW), ease = motion.OUT }),
		-- As high as ever while the line opens over it.
		ui.div {
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			h = M.HEIGHT,
			chip_row {
				name = "chips",
				label = "Chips",
				h = M.HEIGHT,
				pb = 8,
				px = 24,
				chips = ui.each(items, chip, {
					direction = "row",
					gap = 8,
					items = "center",
					key = function(item: B.Chip)
						return item.id
					end,
				}),
			},
		},
	}
end

return M
