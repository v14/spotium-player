-- Settings: the pages on the left, the open one on the right, between the
-- window's two bars. The field over the pages finds a setting in any of
-- them and draws it right there, to be used.

local Button = require("../../ds/button")
local Icon = require("../../ds/icon")
local IconButton = require("../../ds/icon_button")
local Note = require("../../ds/note")
local ask = require("./ask")
local backdrop = require("../backdrop")
local item = require("./item")
local motion = require("../../ds/motion")
local nav = require("../nav")
local scrollbar = require("../../ds/scrollbar")
local state = require("./state")

local PAGES: { item.Page } = {
	require("./appearance"),
	require("./themes"),
	require("./sound"),
	require("./playing"),
	require("./storage"),
	require("./mac"),
	require("./network"),
	require("./about"),
}

local M = {}

M.show, M.toggle, M.escape, M.still = state.show, state.toggle, state.escape, state.still

-- Whether nothing of what is under Settings shows.
function M.covers(): boolean
	return nav.settings:get()
end

local function there(page: item.Page): boolean
	return page.there == nil or page.there()
end

local function current(): item.Page
	local id = state.page:get()
	for _, page in PAGES do
		if page.id == id and there(page) then
			return page
		end
	end
	return PAGES[1]
end

-- Finding --------------------------------------------------------------------

type Found = { id: string, title: string, rows: { string } }

-- What a row found is drawn from: a state holds no functions, so it has the
-- row's name.
local row_named: { [string]: item.Row } = {}

local function holds(all: string, words: { string }): boolean
	all = all:lower()
	for _, word in words do
		if not all:find(word, 1, true) then
			return false
		end
	end
	return true
end

local function shown(hidden: (() -> boolean)?): boolean
	return not (hidden and hidden())
end

local found = ui.computed(function(): { Found }
	local words = {}
	for word in state.find:get():lower():gmatch("%S+") do
		table.insert(words, word)
	end
	local out: { Found } = {}
	if #words == 0 then
		return out
	end
	for _, page in PAGES do
		local rows: { string } = {}
		local function add(row: item.Row)
			local name = `{page.id}/{row.title}`
			row_named[name] = row
			table.insert(rows, name)
		end
		for _, section in if there(page) then page.sections else {} do
			local about = `{page.title} {section.title or ""} {section.words or ""}`
			if shown(section.hidden) then
				if section.node and holds(about, words) then
					add {
						title = section.title or page.title,
						text = `In {page.title}`,
						control = function()
							return Button {
								label = "Open",
								on_click = function()
									state.go(page.id)
								end,
							}
						end,
					}
				end
				for _, row in section.rows or {} do
					local text = if type(row.text) == "string" then row.text else ""
					if shown(row.hidden) and holds(`{about} {row.title} {row.words or ""} {text}`, words) then
						add(row)
					end
				end
			end
		end
		if #rows > 0 then
			table.insert(out, { id = page.id, title = page.title, rows = rows })
		end
	end
	return out
end)

local function results(): Node
	return ui.column {
		id = "settings-found",
		w_full = true,
		gap = 26,
		ui.show(function()
			return #found:get() == 0
		end, function()
			return Note { icon = "search", title = "No such setting", text = "Try another word for it." }
		end),
		ui.each(found, function(_, _, group: State<Found>)
			return ui.column {
				w_full = true,
				gap = 8,
				ui.text {
					function()
						return group:get().title
					end,
					heading = 2,
					align = "left",
					text_size = "$type.14",
					line_height = "$line.20",
					weight = 600,
				},
				ui.div {
					w_full = true,
					rounded = 12,
					overflow = "hidden",
					bg = "$surface.base",
					border = 1,
					border_over = true,
					border_color = "$border.subtle",
					ui.column {
						w_full = true,
						mt = -1,
						ui.each(ui.computed(function()
							return group:get().rows
						end), function(name: string)
							return item.row(row_named[name])
						end, {
							key = function(name: string)
								return name
							end,
							w_full = true,
						}),
					},
				},
			}
		end, {
			key = function(of: any)
				return of.id
			end,
			w_full = true,
			gap = 26,
		}),
	}
end

-- The pages ------------------------------------------------------------------

local function entry(page: item.Page): Node
	local function on(): boolean
		return state.find:get() == "" and current().id == page.id
	end
	return ui.row {
		id = `settings-{page.id}`,
		role = "tab",
		label = page.title,
		selected = on,
		hidden = function()
			return not there(page)
		end,
		focusable = true,
		focus_on_press = false,
		w_full = true,
		h = 36,
		px = 10,
		gap = 11,
		shrink = 0,
		items = "center",
		rounded = 8,
		bg = function()
			return if on() then "$app.selected" else "transparent"
		end,
		color = function()
			return if on() then "$text.primary" else "$text.secondary"
		end,
		hover = { color = "$text.primary" },
		on_click = function()
			state.go(page.id)
		end,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				state.go(page.id)
				return true
			end
			return nil
		end,
		Icon { page.icon, size = 17 },
		ui.text { page.title, grow = 1, basis = 0, min_w = 0, truncate = true, align = "left", text_size = "$type.13.5", weight = 500 },
	}
end

local function find_field(): Node
	local input: any = ui.ref()
	local held = ui.use_state(false)
	local function focus()
		local node = input:get()
		if node then
			node:focus()
			node:select_all()
		end
	end
	nav.find_setting = focus
	ui.on_cleanup(function()
		if nav.find_setting == focus then
			nav.find_setting = nil
		end
	end)
	return ui.row {
		w_full = true,
		h = 34,
		pl = 10,
		pr = 4,
		gap = 8,
		shrink = 0,
		items = "center",
		rounded = 9,
		bg = "$app.field",
		border = 1,
		border_color = function()
			return if held:get() then "$border.strong" else "transparent"
		end,
		cursor = "text",
		role = "group",
		label = "Find a setting",
		focusable = false,
		on_click = function()
			input:get():focus()
		end,
		Icon { "search", size = 15, color = "$text.secondary" },
		ui.input {
			id = "settings-find",
			ref = input,
			label = "Find a setting",
			placeholder = "Find a setting",
			inputmode = "search",
			value = state.find,
			grow = 1,
			basis = 0,
			min_w = 0,
			h = 30,
			p = 0,
			border = 0,
			bg = "transparent",
			text_size = "$type.13",
			focus = { border = 0, shadow = false, outline = 0 },
			on_focus = function()
				held:set(true)
			end,
			on_blur = function()
				held:set(false)
			end,
		},
		IconButton {
			id = "settings-find-clear",
			icon = "close",
			label = "Clear the search",
			size = 24,
			glyph = 13,
			tooltip = false,
			invisible = function()
				return state.find:get() == ""
			end,
			on_click = function()
				state.find:set("")
				input:get():focus()
			end,
		},
	}
end

local function list(): Node
	local tabs: any = {
		role = "tablist",
		label = "Settings",
		w_full = true,
		gap = 2,
		on_key = function(e)
			if e.key ~= "ArrowDown" and e.key ~= "ArrowUp" then
				return nil
			end
			local open: { item.Page } = {}
			for _, page in PAGES do
				if there(page) then
					table.insert(open, page)
				end
			end
			local at = table.find(open, current()) or 1
			state.go(open[math.clamp(at + (if e.key == "ArrowDown" then 1 else -1), 1, #open)].id)
			return true
		end,
	}
	for i, page in PAGES do
		tabs[i] = entry(page)
	end
	return ui.column {
		id = "settings-pages",
		w = ui.computed(function()
			return if ui.window.size:get().width < 1000 then 196 else 232
		end),
		h_full = true,
		shrink = 0,
		p = 12,
		gap = 12,
		rounded = 12,
		bg = "$app.panel",
		border = 1,
		border_over = true,
		border_color = "$border.subtle",
		ui.text { "Settings", heading = 1, px = 6, pt = 4, align = "left", text_size = "$type.18", line_height = "$line.24", weight = 700, letter_spacing = -0.2 },
		find_field(),
		ui.scroll { w_full = true, grow = 1, basis = 0, min_h = 0, scrollbar = scrollbar(), ui.column(tabs) },
	}
end

local function title(words: string): Node
	return ui.text { words, heading = 1, w_full = true, align = "left", text_size = "$type.24", line_height = "$line.30", weight = 700, letter_spacing = -0.4 }
end

local WIDE = 700

local function column(content: Node, name: string): Node
	return ui.scroll {
		id = "settings-page",
		w_full = true,
		h_full = true,
		scrollbar = scrollbar(),
		overscroll = "contain",
		ui.column {
			w_full = true,
			max_w = WIDE + 64,
			mx = "auto",
			px = 32,
			pt = 28,
			pb = 40,
			gap = 26,
			title(name),
			content,
		},
	}
end

local function page_of(id: string): Node
	if id == "" then
		return column(results(), "Found")
	end
	local page = current()
	if page.body then
		return ui.column {
			w_full = true,
			h_full = true,
			items = "center",
			ui.column { w_full = true, h_full = true, max_w = WIDE + 64, px = 32, pt = 28, gap = 18, title(page.title), page.body() },
		}
	end
	local sections: any = { w_full = true, gap = 26 }
	for i, section in page.sections do
		sections[i] = item.section(section)
	end
	return column(ui.column(sections), page.title)
end

local View = ui.component(function(): Node
	return ui.row {
		id = "settings",
		role = "group",
		label = "Settings",
		pointer_events = "auto",
		w_full = true,
		h_full = true,
		gap = 8,
		list(),
		ui.overlay {
			grow = 1,
			basis = 0,
			min_w = 0,
			h_full = true,
			rounded = 12,
			overflow = "hidden",
			bg = backdrop.page,
			border = 1,
			border_over = true,
			border_color = "$border.subtle",
			ui.presence(function()
				return if state.find:get() ~= "" then "" else current().id
			end, page_of, { w_full = true, h_full = true, enter = motion.rise(6), exit = motion.fade(0, 1) }),
			ui.div {
				absolute = true,
				right = 14,
				top = 14,
				IconButton { id = "settings-close", icon = "close", label = "Close Settings", tone = "quiet", size = 32, glyph = 16, on_click = state.close },
			},
		},
		ask.view(),
	}
end)

-- Over what it covers, with room around it where there is none.
function M.view(around: { top: number, sides: number }?): Node
	local sides = if around then around.sides else 0
	return ui.presence(function()
		return if nav.settings:get() then "settings" else nil
	end, function()
		return View {}
	end, {
		absolute = true,
		top = if around then around.top else 0,
		left = sides,
		right = sides,
		bottom = sides,
		pointer_events = "none",
		enter = motion.rise(10),
		exit = motion.fade(0),
	})
end

-- For the sign-in screen, which has no menu: a proxy may be needed first.
function M.button(): Node
	return IconButton { id = "open-settings", icon = "gear", label = "Settings", size = 32, glyph = 18, on_click = state.toggle }
end

return M
