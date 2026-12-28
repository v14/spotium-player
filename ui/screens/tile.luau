-- A tile of Browse: a genre or a mood, in its own colour with its picture
-- set askew at the corner.

local B = require("../bridge")
local format = require("../format")
local menus = require("./menus")
local open = require("./open")
local press = require("./press")
local skeleton = require("../ds/skeleton")

local M = {}

M.TALL = 104

local COLUMNS: any = {
	{ max_width = 1100, style = { cols = 4 } },
	{ max_width = 820, style = { cols = 3 } },
	{ max_width = 560, style = { cols = 2 } },
}

function M.view(card: B.Card, live: State<any>): Node
	local function read(): B.Card
		return live:get()
	end
	local function go()
		open.card(live:peek(), nil)
	end
	return ui.overlay {
		role = "button",
		label = function()
			return read().title
		end,
		focusable = true,
		focus_on_press = false,
		min_w = 0,
		h = M.TALL,
		rounded = 10,
		overflow = "hidden",
		bg = "$app.quiet",
		hover = { bg = "$app.quiet.hover" },
		active = { scale = 0.985 },
		on_click = go,
		on_key = press(go),
		context_menu_style = menus.style,
		context_menu = function()
			return menus.card(live:peek())
		end,
		ui.show(function()
			return format.alpha(read().color, 1) ~= nil
		end, function()
			return ui.div {
				absolute = true,
				left = 0,
				right = 0,
				top = 0,
				bottom = 0,
				gradient = function()
					local color = read().color
					return {
						angle = 120,
						stops = { { 0, format.alpha(color, 0.62) or "#00000000" }, { 1, format.alpha(color, 0.34) or "#00000000" } },
					}
				end,
			}
		end),
		ui.show(function()
			return read().image ~= nil
		end, function()
			return ui.div {
				absolute = true,
				right = -14,
				bottom = -8,
				w = 74,
				h = 74,
				rounded = 6,
				overflow = "hidden",
				rotate = 22,
				shadow = "$shadow.md",
				ui.image {
					src = function()
						return read().image or ""
					end,
					label = "",
					w_full = true,
					h_full = true,
					fit = "cover",
				},
			}
		end),
		ui.text {
			function()
				return read().title
			end,
			literal = true,
			w_full = true,
			p = 14,
			pr = 44,
			lines = 3,
			truncate = true,
			align = "left",
			text_size = "$type.15.5",
			line_height = "$line.20",
			weight = 700,
			letter_spacing = -0.2,
		},
	}
end

function M.grid(read: any): Node
	return ui.each(read, function(card: B.Card, _index: any, live: State<any>)
		return M.view(card, live)
	end, {
		grid = true,
		cols = 5,
		gap = 14,
		w_full = true,
		queries = COLUMNS,
		key = function(card: B.Card)
			return card.id
		end,
	})
end

function M.bones(): Node
	local out: any = { grid = true, cols = 5, gap = 14, w_full = true, opacity = skeleton.breath(), queries = COLUMNS }
	for i = 1, 15 do
		out[i] = ui.div { h = M.TALL, min_w = 0, rounded = 10, bg = "$app.well" }
	end
	return ui.div(out)
end

return M
