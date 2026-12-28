-- What one does with a page: play, shuffle, save and the rest on one side,
-- the search in it and its order on the other.

local B = require("../bridge")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local dj = require("./dj")
local header = require("./header")
local local_files = require("./local_files")
local menus = require("./menus")
local invite = require("./invite")
local motion = require("../ds/motion")
local pane = require("../ds/pane")
local prompted = require("./prompted")
local rating = require("./rating")
local shuffle = require("./shuffle")
local unplayed = require("./unplayed")

local ORDERS: { { by: B.SortBy, label: string } } = {
	{ by = "custom", label = "Original order" },
	{ by = "title", label = "Title" },
	{ by = "artist", label = "Artist" },
	{ by = "album", label = "Album" },
	{ by = "added", label = "Date added" },
	{ by = "date", label = "Date" },
	{ by = "duration", label = "Length" },
}

local function send_sort(by: B.SortBy, descending: boolean)
	B.send("sort", { by = by, descending = descending })
end

local EPISODES: { [string]: string } = { custom = "Newest first", title = "Title", date = "Date", duration = "Length" }

local Sort = ui.component(function(props: { show: boolean }): Node
	local function named(order: { by: B.SortBy, label: string }): string
		return if props.show then EPISODES[order.by] or order.label else order.label
	end
	local open = ui.use_state(false)
	local function now(): string
		local page = B.page:get()
		for _, order in ORDERS do
			if page and order.by == page.sort then
				return named(order)
			end
		end
		return named(ORDERS[1])
	end
	local function choose(by: B.SortBy)
		local page = B.page:peek()
		if page and page.sort == by and by ~= "custom" then
			send_sort(by, not page.descending)
		else
			-- Newest first is what one looks for.
			send_sort(by, by == "added" or by == "date")
		end
	end
	return Menu.menu {
		open = open,
		label = "Sort by",
		w = 200,
		anchor = ui.row {
			id = "sort",
			invisible = B.bare,
			role = "button",
			label = function()
				return `Sort by: {now()}`
			end,
			focusable = true,
			focus_on_press = false,
			h = 32,
			px = 10,
			gap = 7,
			items = "center",
			rounded = 8,
			color = "$text.secondary",
			hover = { bg = "$hover", color = "$text.primary" },
			on_click = ui.toggle(open),
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					open:set(true)
					return true
				end
				return nil
			end,
			ui.text { now, text_size = "$type.13", hidden = false, queries = { { max_width = 520, style = { hidden = true } } } },
			ui.row {
				rotate = ui.tween(
					ui.computed(function()
						local page = B.page:get()
						return page ~= nil and page.sort ~= "custom" and not page.descending
					end),
					{ from = 0, to = 180, duration = motion.ms(motion.BASE), ease = motion.OUT }
				),
				ui.show(function()
					local page = B.page:get()
					return page == nil or page.sort == "custom"
				end, Icon { "sort", size = 16 }, Icon { "arrow", size = 14 }),
			},
		},
		lines = function()
			local page = B.page:peek()
			local out = {}
			for _, order in ORDERS do
				if props.show and not EPISODES[order.by] or not props.show and order.by == "date" then
					continue
				end
				table.insert(out, MenuItem {
					label = named(order),
					checked = page ~= nil and page.sort == order.by,
					on_click = function()
						choose(order.by)
					end,
				})
			end
			return out
		end,
	}
end)

local CLOSED, OPEN = 36, 200

-- A glass that opens into a field when it is used, and stays open while it
-- has words.
local Filter = ui.component(function(props: { field: any }): Node
	local page = B.page:peek()
	local text = ui.use_state(if page then page.filter else "")
	local sent = text:peek()
	-- One question per pause in the typing, not one per letter.
	local rested = ui.debounced(text, 90)
	ui.effect(function()
		local now = rested:get()
		if now ~= sent then
			sent = now
			B.send("filter", { text = now })
		end
	end)
	local held = ui.use_state(false)
	local open = ui.computed(function(): boolean
		return held:get() or text:get() ~= ""
	end)
	return ui.row {
		id = "filter-box",
		role = "group",
		label = "Search in this page",
		focusable = false,
		w = ui.tween(open, { from = CLOSED, to = OPEN, duration = motion.ms(240), ease = motion.OUT }),
		shrink = 1,
		min_w = CLOSED,
		overflow = "hidden",
		invisible = B.bare,
		h = 36,
		pr = 3,
		items = "center",
		rounded = 8,
		bg = function()
			return if open:get() then "$app.field" else "transparent"
		end,
		color = function()
			return if open:get() then "$text.primary" else "$text.secondary"
		end,
		hover = { bg = "$app.field.hover", color = "$text.primary" },
		cursor = function()
			return if open:get() then "text" else "default"
		end,
		on_click = function()
			props.field:get():focus()
		end,
		ui.row {
			w = CLOSED,
			h = 36,
			shrink = 0,
			items = "center",
			justify = "center",
			tooltip = "Search in this page",
			tooltip_delay = 600,
			Icon { "search", size = 18 },
		},
		ui.input {
			id = "filter",
			ref = props.field,
			label = "Filter songs",
			placeholder = "Search in this page",
			inputmode = "search",
			value = text,
			grow = 1,
			basis = 0,
			min_w = 0,
			h = 26,
			p = 0,
			border = 0,
			bg = "transparent",
			text_size = "$type.13",
			focus = { border = 0, shadow = false, outline = 0 },
			opacity = ui.tween(open, { from = 0, to = 1, duration = motion.ms(motion.BASE) }),
			on_focus = function()
				held:set(true)
			end,
			on_blur = function()
				held:set(false)
			end,
			on_key = function(e)
				if e.key == "Escape" then
					if text:peek() == "" then
						props.field:get():blur()
						held:set(false)
					else
						text:set("")
					end
					return true
				end
				return nil
			end,
		},
		IconButton {
			id = "filter-clear",
			icon = "close",
			label = "Clear the filter",
			size = 24,
			glyph = 13,
			tooltip = false,
			invisible = function()
				return text:get() == ""
			end,
			on_click = function()
				text:set("")
				props.field:get():focus()
			end,
		},
	}
end)

-- An artist says it in its details, before or instead of the page.
local function following(page: B.Page): boolean?
	local artist = B.artist:get()
	if page.kind == "artist" and artist and artist.uri == page.uri and artist.following ~= nil then
		return artist.following
	end
	return page.saved
end

-- Follow an artist or a podcast.
local function follow(read: () -> B.Page): Node
	local function on(): boolean
		return following(read()) == true
	end
	local function press()
		local page = read()
		B.send(if page.kind == "artist" then "follow" else "save_page", { uri = page.uri, on = not on() })
	end
	return ui.row {
		id = "follow",
		role = "button",
		label = function()
			return if on() then "Following" else "Follow"
		end,
		pressed = on,
		focusable = true,
		focus_on_press = false,
		h = 34,
		mx = 6,
		px = 16,
		items = "center",
		rounded = 17,
		border = 1,
		border_color = function()
			return if on() then "$accent" else "$border.strong"
		end,
		hover = { bg = "$hover" },
		active = { bg = "$pressed", scale = 0.97 },
		on_click = press,
		on_key = function(e)
			if e.key == "Enter" then
				press()
				return true
			end
			return nil
		end,
		ui.text {
			function()
				return if on() then "Following" else "Follow"
			end,
			text_size = "$type.13",
			weight = 600,
		},
	}
end

local More = ui.component(function(props: { read: () -> B.Page }): Node
	local open = ui.use_state(false)
	return ui.menu(pane.look {
		open = open,
		label = "More",
		placement = { side = "bottom", align = "start", offset = 6 },
		w = 226,
		anchor = IconButton {
			id = "more",
			icon = "more",
			label = "More",
			size = 40,
			glyph = 22,
			on_click = function()
				open:set(not open:peek())
			end,
		},
		build = function()
			local page = props.read()
			return menus.place(page.uri, page.title, page.kind, page.image, page.saved)[1]
		end,
	})
end)

local M = {}

M.HEIGHT = 68

function M.view(read: () -> B.Page, field: any): Node
	local kind = read().kind
	local uri = read().uri
	-- DJ has no songs to shuffle, search or sort.
	local listed = not read().is_dj
	local followed = kind == "artist" or kind == "show"
	return ui.row {
		id = "actions",
		w_full = true,
		h = M.HEIGHT,
		pl = 24,
		pr = 18,
		gap = 6,
		items = "center",
		ui.div { mr = 8, shrink = 0, header.play_button(48, "play-page") },
		if listed then nil else dj.pick(),
		if listed and kind ~= "show" then shuffle.page("shuffle-page", "page", function()
			return read().total == 0 or read().error ~= nil
		end) else nil,
		ui.show(function()
			return following(read()) ~= nil
		end, function()
			if followed then
				return follow(read)
			end
			return IconButton {
				id = "save-page",
				icon = function()
					return if read().saved then "check-circle" else "add-circle"
				end,
				label = function()
					return if read().saved then "Remove from Your Library" else "Add to Your Library"
				end,
				pressed = function()
					return read().saved == true
				end,
				color = function()
					return if read().saved then "$accent" else "$text.secondary"
				end,
				size = 40,
				glyph = 22,
				on_click = function()
					local page = read()
					B.send("save_page", { uri = page.uri, on = not page.saved })
				end,
			}
		end),
		if kind == "playlist"
			then ui.show(function()
				return invite.can(uri)
			end, function()
				return IconButton {
					id = "invite",
					icon = "invite",
					label = "Invite others to edit",
					size = 40,
					glyph = 22,
					on_click = invite.edit,
				}
			end)
			else nil,
		if kind == "local" then local_files.buttons() else nil,
		More { read = read },
		if kind == "show" then rating.pill(uri) else nil,
		if kind == "playlist" then prompted.pill(uri) else nil,
		if kind == "show" then ui.div { ml = 6, shrink = 0, unplayed(read) } else nil,
		ui.div { grow = 1, basis = 0 },
		-- An artist's few popular songs need neither, and an album keeps its order.
		if listed and kind ~= "artist" then Filter { field = field } else nil,
		if listed and kind ~= "artist" and kind ~= "album" then Sort { show = kind == "show" } else nil,
	}
end

return M
