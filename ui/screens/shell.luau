-- The signed-in window: the bar on top, three panes, and the player along
-- the foot. What opens over them is in over.luau.

local B = require("../bridge")
local Notice = require("./notice")
local Page = require("./page")
local aside = require("./aside")
local backdrop = require("./backdrop")
local columns = require("./columns")
local flight = require("./flight")
local full = require("./full")
local head = require("./head")
local home = require("./home")
local local_files = require("./local_files")
local lyrics = require("./lyrics")
local motion = require("../ds/motion")
local nav = require("./nav")
local panes = require("./panes")
local Place = require("./place")
local player_bar = require("./player_bar")
local search = require("./search")
local shortcuts = require("./shortcuts")
local settings = require("./settings/view")
local sidebar = require("./sidebar")
local top_bar = require("./top_bar")

local AROUND = 8

-- The gap between the library and the page, which is also its edge. Over the
-- page the library has none to drag.
local function seam(edge: panes.Library): Node
	local over, held = ui.use_state(false), ui.use_state(false)
	return ui.row {
		id = "library-edge",
		role = "slider",
		label = "Your Library's width",
		value = edge.width,
		min = panes.COVERS,
		max = panes.MOST,
		focusable = true,
		focus_on_press = false,
		w = panes.GAP,
		h_full = true,
		shrink = 0,
		justify = "center",
		items = "center",
		cursor = "col_resize",
		invisible = nav.library,
		on_hover = function(inside)
			over:set(inside)
		end,
		on_press = function(e)
			held:set(true)
			edge.take(e.x)
		end,
		on_pointer_move = function(e)
			edge.move(e.x)
		end,
		on_release = function()
			held:set(false)
			edge.drop()
		end,
		on_double_click = panes.toggle_library,
		on_key = function(e)
			if e.key == "ArrowLeft" or e.key == "ArrowRight" then
				edge.nudge(if e.key == "ArrowLeft" then -20 else 20)
				return true
			end
			return nil
		end,
		ui.div {
			w = 2,
			h_full = true,
			my = 14,
			rounded = 1,
			bg = "$border.strong",
			pointer_events = "none",
			opacity = ui.tween(
				ui.computed(function()
					return over:get() or held:get()
				end),
				{ from = 0, to = 1, duration = motion.BASE }
			),
		},
	}
end

-- The page's side of the window. The wide library may be see-through, so its
-- edge takes the page away as it comes over it. The page itself keeps its
-- size and its place, and is there again as it was.
local function page_side(edge: panes.Library, card: Node): Node
	local back = ui.computed(function(): number
		return -edge.over:get()
	end)
	return ui.div {
		grow = 1,
		basis = 0,
		min_w = 0,
		h_full = true,
		relative = true,
		-- Under the wide library it lets the pointer through to that.
		pointer_events = function(): boolean
			return not nav.library:get()
		end,
		ui.div {
			id = "page-side",
			absolute = true,
			top = 0,
			bottom = 0,
			right = 0,
			left = edge.over,
			rounded = 12,
			overflow = "hidden",
			invisible = edge.covers,
			ui.div {
				absolute = true,
				top = 0,
				bottom = 0,
				right = 0,
				left = back,
				card,
			},
		},
		ui.column {
			absolute = true,
			left = 12,
			right = 12,
			bottom = 12,
			gap = 10,
			pointer_events = "none",
			ui.show(function()
				return not full.covers:get()
			end, function()
				return Notice {}
			end),
			player_bar.said(),
		},
	}
end

local Body = ui.component(function(): Node
	local edge = panes.library()
	return ui.overlay {
		grow = 1,
		basis = 0,
		min_h = 0,
		w_full = true,
		ui.row {
			w_full = true,
			h_full = true,
			invisible = settings.covers,
			-- Wide, the library lies over its own place and the page's.
			ui.div { w = edge.width, h_full = true, shrink = 0, sidebar(edge) },
			seam(edge),
			page_side(edge, ui.overlay {
				id = "card",
				ref = flight.ground,
				w_full = true,
				h_full = true,
				container = true,
				rounded = 12,
				overflow = "hidden",
				bg = backdrop.page,
				on_resize = function(size: any)
					head.width:set(size.w)
				end,
				border = 1,
				border_over = true,
				border_color = "$border.subtle",
				backdrop.home(),
				ui.presence(nav.current, function(place)
					if place == B.HOME then
						return home {}
					elseif place == B.SEARCH then
						return search {}
					elseif nav.is_place(place) then
						return Place {}
					end
					return if nav.is_page(place) then columns.fresh(function()
						return Page {}
					end) else ui.div { w_full = true, h_full = true }
				end, {
					w_full = true,
					h_full = true,
					enter = motion.rise(8),
				}),
				lyrics.view(),
			}),
			aside.beside {},
		},
		settings.view(),
		aside.over(),
	}
end)

return function(): Node
	return ui.overlay {
		id = "shell",
		w_full = true,
		h_full = true,
		-- The mouse's side buttons, and the trackpad's swipe between pages.
		on_aux_click = shortcuts.mouse,
		on_navigate = function(e)
			if e.direction == "back" then
				shortcuts.back()
			else
				nav.forward()
			end
		end,
		-- Music dropped on the window is imported, once that is confirmed.
		on_file_hover = local_files.hover,
		on_file_drop = local_files.drop,
		backdrop.window(),
		ui.column {
			w_full = true,
			h_full = true,
			p = AROUND,
			gap = AROUND,
			top_bar.view(),
			Body {},
			player_bar.view {},
		},
		flight.view(),
		local_files.landing(),
	}
end
