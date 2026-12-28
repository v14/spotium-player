-- The bar over everything: back and forward, Home and the search, and at
-- its end what is new, what friends play, and the listener's account.

local B = require("../bridge")
local BarGlass = require("../ds/bar_glass")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local Offline = require("./offline")
local entries = require("./entries")
local links = require("./links")
local motion = require("../ds/motion")
local backdrop = require("./backdrop")
local nav = require("./nav")
local panes = require("./panes")
local settings = require("./settings/view")

local M = {}

M.HEIGHT = 52
local FIELD, SEARCH = 38, 440

-- The search -------------------------------------------------------------

-- What stands in the field. The results are the search's own screen
-- (search.luau), which opens with the first letter.
M.text = ui.state("search-text", "")
local text = M.text

-- Every letter is asked for at once: the app waits for a pause itself, and
-- never shows an older answer over a newer one.
local sent = text:peek()
local function follow(link: string)
	sent = ""
	text:set("")
	B.send("open_link", { url = link })
end
ui.effect(function()
	local words = text:get()
	if words ~= sent then
		-- A pasted link opens.
		local link = if links.pasted(sent, words) then links.of(words) else nil
		if link then
			follow(link)
			return
		end
		sent = words
		if words:find("%S") and nav.current:peek() ~= B.SEARCH then
			nav.open(B.SEARCH)
		end
		B.send("search", { text = words })
	end
end)

-- The words are the results' own: they go with them, and come back with them.
local kept = ""
local at = nav.current:peek()
ui.effect(function()
	local before = at
	at = nav.current:get()
	if before == B.SEARCH and at ~= B.SEARCH then
		kept = text:peek()
		sent = ""
		text:set("")
	elseif at == B.SEARCH and before ~= B.SEARCH and text:peek() == "" then
		sent = kept
		text:set(kept)
	end
end)

local Search = ui.component(function(): Node
	local input: any = ui.ref()
	local held = ui.use_state(false)
	ui.on_cleanup(nav.on_search(function()
		local node = input:get()
		if node then
			node:focus()
			node:select_all()
		end
	end))
	return ui.row {
		w = SEARCH,
		min_w = 160,
		shrink = 1,
		h = FIELD,
		pl = 13,
		pr = 7,
		gap = 8,
		items = "center",
		rounded = FIELD / 2,
		bg = "$app.quiet",
		role = "group",
		label = "Search",
		-- Pressed anywhere, its field takes the keys.
		focusable = false,
		border = 1,
		border_color = function()
			return if held:get() then "$border.strong" else "transparent"
		end,
		hover = { bg = "$app.quiet.hover" },
		cursor = "text",
		on_click = function()
			input:get():focus()
		end,
		Icon { "search", size = 18, color = "$text.secondary" },
		ui.input {
			id = "search",
			ref = input,
			label = "Search Spotify",
			placeholder = "What do you want to play?",
			inputmode = "search",
			value = text,
			grow = 1,
			basis = 0,
			min_w = 0,
			h = 30,
			p = 0,
			border = 0,
			bg = "transparent",
			text_size = "$type.14",
			focus = { border = 0, shadow = false, outline = 0 },
			on_focus = function()
				held:set(true)
			end,
			on_blur = function()
				held:set(false)
			end,
			on_key = function(e)
				if e.key == "Escape" then
					if text:peek() == "" then
						input:get():blur()
					else
						text:set("")
					end
					return true
				elseif e.key == "Enter" and links.of(text:peek()) then
					follow(links.of(text:peek()) :: string)
					return true
				elseif e.key == "Enter" and text:peek():find("%S") then
					-- Back to the results, from a page one went on to.
					nav.open(B.SEARCH)
					return true
				end
				return nil
			end,
		},
		IconButton {
			id = "search-clear",
			icon = "close",
			label = "Clear the search",
			size = 26,
			glyph = 14,
			tooltip = false,
			invisible = function()
				return text:get() == ""
			end,
			on_click = function()
				text:set("")
				input:get():focus()
			end,
		},
		ui.div { w = 1, h = 20, shrink = 0, bg = "$border.strong" },
		IconButton {
			id = "search-browse",
			icon = entries.BROWSE.icon,
			label = "Browse",
			size = 30,
			glyph = 19,
			color = function()
				return if nav.current:get() == entries.BROWSE.uri then "$text.primary" else "$text.secondary"
			end,
			on_click = function()
				nav.open(entries.BROWSE.uri)
			end,
		},
	}
end)

-- The bar ----------------------------------------------------------------

local function arrow(id: string, icon: string, label: string, can: () -> boolean, go: () -> ()): Node
	return IconButton {
		id = id,
		icon = icon,
		label = label,
		size = 32,
		glyph = 20,
		disabled = function()
			return not can()
		end,
		on_click = go,
	}
end

local Account = ui.component(function(): Node
	local menu = ui.use_state(false)
	local function name(): string
		return B.session:get().name or "Your account"
	end
	return Menu.menu {
		open = menu,
		label = "Account",
		w = 200,
		anchor = ui.row {
			id = "account",
			role = "button",
			label = name,
			focusable = true,
			focus_on_press = false,
			w = FIELD,
			h = FIELD,
			items = "center",
			justify = "center",
			rounded = FIELD / 2,
			bg = "$app.quiet",
			hover = { bg = "$app.quiet.hover" },
			active = { scale = 0.95 },
			on_click = ui.toggle(menu),
			on_key = function(e)
				if e.key == "Enter" then
					menu:set(true)
					return true
				end
				return nil
			end,
			Cover {
				src = function()
					return B.session:get().image
				end,
				size = 28,
				rounded = 14,
				icon = "person",
			},
		},
		lines = function()
			return {
				ui.text {
					B.session:peek().name or "Your account",
					literal = true,
					w_full = true,
					truncate = true,
					align = "left",
					px = 9,
					pt = 7,
					pb = 6,
					text_size = "$type.12",
					color = "$text.secondary",
				},
				MenuItem {
					label = "Settings",
					on_click = function()
						settings.show()
					end,
				},
				MenuItem {
					label = "Sign out",
					on_click = function()
						B.send("sign_out")
					end,
				},
			}
		end,
	}
end)

-- Friends have a button once there is something of them.
local function friends(): Node
	return ui.show(panes.friends, function()
		return IconButton {
			id = "open-friends",
			icon = "friends",
			label = function()
				return if panes.shows("friends") then "Close friend activity" else "Open friend activity"
			end,
			size = 34,
			glyph = 19,
			pressed = function()
				return panes.shows("friends")
			end,
			color = function()
				return if panes.shows("friends") then "$accent" else "$text.secondary"
			end,
			on_click = function()
				panes.toggle_aside("friends")
			end,
		}
	end)
end

-- Where the bar's first button may stand: after the window's own, which keep
-- their size when the listener makes everything else smaller.
local first = ui.computed(function(): number
	if ui.window.full_screen:get() then
		return 8
	end
	local lights = ui.window.controls:get()
	return math.max(84, if lights then lights.x + lights.width + 2 else 0)
end)

function M.view(): Node
	return BarGlass {
		id = "top-bar",
		wash = backdrop.bars,
		w_full = true,
		h = M.HEIGHT,
		shrink = 0,
		radius = 12,
		window_drag = true,
		ui.row {
			w_full = true,
			h = M.HEIGHT,
			pr = 7,
			gap = 16,
			items = "center",
			-- Clear of the window's own buttons.
			ui.row {
				grow = 1,
				basis = 0,
				gap = 2,
				items = "center",
				pl = ui.tween(first, { duration = motion.ms(500) }),
				arrow("back", "chevron-left", "Back", nav.can_back, nav.back),
				arrow("forward", "chevron", "Forward", nav.can_forward, nav.forward),
			},
			ui.row {
				shrink = 1,
				min_w = 0,
				gap = 8,
				items = "center",
				IconButton {
					id = "home",
					icon = "home",
					label = "Home",
					tone = "quiet",
					size = FIELD,
					glyph = 20,
					pressed = function()
						return nav.current:get() == B.HOME
					end,
					on_click = nav.home,
				},
				Search {},
			},
			ui.row { grow = 1, basis = 0, justify = "end", items = "center", gap = 2,
				ui.div { mr = 6, shrink = 0, Offline {} },
				entries.button(entries.NEWS, 34),
				friends(),
				ui.div { ml = 6, shrink = 0, Account {} },
			},
		},
	}
end

return M
