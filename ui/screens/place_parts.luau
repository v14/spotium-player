-- What a page says of its thing beside its sections: numbers, words, pictures
-- and links.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local press = require("./press")
local shelf = require("./shelf")
local skeleton = require("../ds/skeleton")

local M = {}

type Fact = { label: string, value: string }

local INSET = 24

local function fact_key(it: Fact): string
	return it.label
end

-- A few numbers in a line: each large, with what it counts under it.
function M.facts(read: any): Node
	return ui.each(read, function(first: Fact, _index: any, live: State<any>)
		return ui.column {
			shrink = 0,
			max_w = 320,
			gap = 2,
			ui.text {
				function()
					return live:get().value
				end,
				literal = true,
				max_w = "100%",
				truncate = true,
				align = "left",
				text_size = "$type.15",
				line_height = "$line.21",
				weight = 600,
			},
			ui.text { first.label, literal = true, align = "left", text_size = "$type.12.5", line_height = "$line.17", color = "$text.secondary" },
		}
	end, { id = "facts", direction = "row", flex_wrap = true, w_full = true, px = INSET, gap_x = 32, gap_y = 14, key = fact_key })
end

-- The same on tiles, where they are what one came for.
function M.numbers(read: any): Node
	return ui.each(read, function(first: Fact, _index: any, live: State<any>)
		return ui.column {
			min_w = 0,
			px = 18,
			py = 16,
			gap = 4,
			rounded = 12,
			bg = "$app.quiet",
			ui.text {
				function()
					return live:get().value
				end,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.30",
				line_height = "$line.38",
				weight = 700,
				letter_spacing = -0.6,
			},
			ui.text { first.label, literal = true, w_full = true, truncate = true, align = "left", text_size = "$type.13", color = "$text.secondary" },
		}
	end, {
		id = "facts",
		grid = true,
		cols = 4,
		gap = 12,
		w_full = true,
		px = INSET,
		queries = { { max_width = 880, style = { cols = 2 } } },
		key = fact_key,
	})
end

function M.number_bones(count: number): Node
	local out: any = {
		grid = true,
		cols = 4,
		gap = 12,
		w_full = true,
		px = INSET,
		opacity = skeleton.breath(),
		queries = { { max_width = 880, style = { cols = 2 } } },
	}
	for i = 1, count do
		out[i] = ui.div { h = 91, min_w = 0, rounded = 12, bg = "$app.well" }
	end
	return ui.div(out)
end

-- Names against their numbers, one to a line: an artist's towns.
function M.table(title: string, read: any): Node
	return ui.column {
		w_full = true,
		px = INSET,
		gap = 10,
		shelf.heading_row(title),
		ui.each(read, function(first: Fact, _index: any, live: State<any>)
			return ui.row {
				w_full = true,
				max_w = 560,
				h = 36,
				gap = 16,
				items = "center",
				ui.text { first.label, literal = true, grow = 1, basis = 0, min_w = 0, truncate = true, align = "left", text_size = "$type.14", weight = 500 },
				ui.text {
					function()
						return live:get().value
					end,
					literal = true,
					shrink = 0,
					text_size = "$type.13",
					color = "$text.secondary",
				},
			}
		end, { w_full = true, key = fact_key }),
	}
end

local LONG = 620

-- Its words. Long ones open on a press.
M.Words = ui.component(function(props: { read: () -> string }): Node
	local all = ui.use_state(false)
	local function long(): boolean
		local text = props.read()
		local _, breaks = text:gsub("\n", "")
		return #text > LONG or breaks > 7
	end
	local function toggle()
		all:set(not all:peek())
	end
	return ui.column {
		w_full = true,
		px = INSET,
		gap = 8,
		ui.text {
			props.read,
			id = "place-text",
			literal = true,
			wrap = true,
			w_full = true,
			max_w = 760,
			lines = function()
				return if long() and not all:get() then 7 else 10000
			end,
			truncate = true,
			align = "left",
			text_size = "$type.14",
			line_height = "$line.22",
			color = "$text.secondary",
		},
		ui.show(long, function()
			return ui.text {
				function()
					return if all:get() then "Show less" else "Show more"
				end,
				id = "place-text-more",
				role = "button",
				focusable = true,
				focus_on_press = false,
				cursor = "pointer",
				hover = { underline = true },
				text_size = "$type.13",
				weight = 600,
				on_click = toggle,
				on_key = press(toggle),
			}
		end),
	}
end)

function M.text_bones(count: number): Node
	local out: any = { w_full = true, max_w = 808, px = INSET, gap = 11, opacity = skeleton.breath() }
	for i = 1, count do
		out[i] = skeleton.bar { w = if i == count then "46%" elseif i % 3 == 0 then "92%" else "100%", h = 11 }
	end
	return ui.column(out)
end

function M.pictures(read: any): Node
	return ui.scroll_x {
		w_full = true,
		scroll_padding = INSET,
		ui.each(read, function(src: string)
			return Cover {
				src = function()
					return src
				end,
				size = 172,
				rounded = 10,
			}
		end, {
			direction = "row",
			gap = 12,
			px = INSET,
			key = function(src: string)
				return src
			end,
		}),
	}
end

-- Pages elsewhere: tickets, an artist's own sites. The browser opens them.
function M.links(read: any, tickets: boolean): Node
	return ui.each(read, function(first: B.Link, _index: any, live: State<any>)
		local function go()
			B.send("open_link", { url = (live:peek() :: B.Link).url })
		end
		return ui.row {
			role = "link",
			label = function()
				local it: B.Link = live:get()
				local words = if it.subtitle and it.subtitle ~= "" then `{it.title}, {it.subtitle}` else it.title
				return if tickets then `Tickets from {words}` else words
			end,
			focusable = true,
			focus_on_press = false,
			max_w = "100%",
			min_w = if tickets then 260 else nil,
			h = if tickets then 56 else 36,
			px = 16,
			gap = 12,
			items = "center",
			rounded = if tickets then 12 else 18,
			bg = "$app.quiet",
			hover = { bg = "$app.quiet.hover" },
			active = { bg = "$app.quiet.pressed" },
			on_click = go,
			on_key = press(go),
			ui.column {
				grow = if tickets then 1 else nil,
				min_w = 0,
				gap = 1,
				ui.text { first.title, literal = true, max_w = "100%", truncate = true, align = "left", text_size = "$type.13.5", line_height = "$line.18", weight = 600 },
				ui.show(function()
					return (live:get().subtitle or "") ~= ""
				end, function()
					return ui.text {
						function()
							return live:get().subtitle or ""
						end,
						literal = true,
						max_w = "100%",
						truncate = true,
						align = "left",
						text_size = "$type.12.5",
						line_height = "$line.17",
						color = "$text.secondary",
					}
				end),
			},
			Icon { "out", size = 15, color = "$text.tertiary" },
		}
	end, {
		id = "links",
		direction = "row",
		flex_wrap = true,
		w_full = true,
		px = INSET,
		gap = 10,
		key = function(it: B.Link)
			return it.url
		end,
	})
end

return M
