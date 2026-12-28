-- Home: what the listener came back to lately, then shelves to look along.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Note = require("../ds/note")
local card = require("./card")
local entries = require("./entries")
local menus = require("./menus")
local nav = require("./nav")
local now = require("./now")
local open = require("./open")
local pill = require("./pill")
local press = require("./press")
local scrollbar = require("../ds/scrollbar")
local shelf = require("./shelf")
local skeleton = require("../ds/skeleton")

local INSET, TILE, MOST = 24, 60, 8

local COLUMNS: any = { { max_width = 940, style = { cols = 2 } }, { max_width = 440, style = { cols = 1 } } }

local function tile(item: B.Card, _index: any, live: State<any>): Node
	local over = ui.use_state(false)
	local art = ui.ref()
	local function read(): B.Card
		return live:get()
	end
	local function go()
		open.card(live:peek(), art:peek())
	end
	return ui.row {
		role = "button",
		label = function()
			return read().title
		end,
		focusable = true,
		focus_on_press = false,
		min_w = 0,
		h = TILE,
		pr = 8,
		gap = 10,
		items = "center",
		rounded = 8,
		overflow = "hidden",
		bg = "$app.quiet",
		hover = { bg = "$app.quiet.hover" },
		active = { bg = "$app.quiet.pressed" },
		on_hover = function(inside)
			over:set(inside)
		end,
		on_click = go,
		on_key = press(go),
		context_menu_style = menus.style,
		context_menu = function()
			return menus.card(live:peek())
		end,
		ui.div {
			ref = art,
			shrink = 0,
			Cover {
				src = function()
					return read().image
				end,
				size = TILE,
				rounded = 0,
				icon = if item.kind == "artist" then "person" else nil,
				own = item.kind,
			},
		},
		ui.text {
			function()
				return read().title
			end,
			literal = true,
			grow = 1,
			basis = 0,
			lines = 2,
			truncate = true,
			align = "left",
			text_size = "$type.13",
			line_height = "$line.18",
			weight = 600,
			color = function()
				return if now.is(read().uri) then "$accent" else "$text.primary"
			end,
		},
		card.play_button(function()
			local it = read()
			return { uri = it.uri, kind = it.kind, name = it.title }
		end, over, 32),
	}
end

-- What Home shows: all of it, or only music or podcasts.
local function filters(): Node
	local all = ui.computed(function(): { { id: string, label: string } }
		local home = B.home:get()
		return if home then home.filters or {} else {}
	end)
	local function on(id: string): boolean
		local home = B.home:get()
		return home ~= nil and (home.filter or "all") == id
	end
	return ui.show(function()
		return #all:get() > 1
	end, function()
		return ui.each(all, function(one: { id: string, label: string })
			return pill.view {
				id = `home-{one.id}`,
				label = one.label,
				on = function()
					return on(one.id)
				end,
				press = function()
					if not on(one.id) then
						B.send("home_filter", { id = one.id })
					end
				end,
			}
		end, {
			id = "home-filters",
			role = "tablist",
			label = "Show",
			direction = "row",
			gap = 8,
			key = function(one: { id: string, label: string })
				return one.id
			end,
		} :: any)
	end)
end

-- How far Home was scrolled: it comes back as it was left.
local place = 0

return ui.component(function(): Node
	local offset = ui.use_state(if nav.returning() then place else 0)
	ui.on_cleanup(function()
		place = offset:peek()
	end)
	-- What stands here from before stays until the app has newer.
	B.send("home_shown")
	local recent = ui.computed(function(): { B.Card }
		local home = B.home:get()
		return if home then table.move(home.recent, 1, math.min(#home.recent, MOST), 1, {}) else {}
	end)
	local shelves = ui.computed(function(): { B.Shelf }
		local home = B.home:get()
		return if home then home.shelves else {}
	end)
	local state = ui.computed(function(): string
		local home = B.home:get()
		if home and (#home.recent > 0 or #home.shelves > 0) then
			return "ready"
		elseif home and home.error then
			return "error"
		elseif home and not home.loading then
			return "empty"
		end
		return "loading"
	end)
	return ui.scroll {
		id = "home-page",
		w_full = true,
		h_full = true,
		offset = offset,
		scrollbar = scrollbar(8),
		ui.column {
			w_full = true,
			pt = 26,
			pb = 24,
			gap = 26,
			ui.column {
				w_full = true,
				px = INSET,
				gap = 18,
				ui.row {
					w_full = true,
					gap = 12,
					items = "center",
					ui.text {
						function()
							local home = B.home:get()
							return if home and home.greeting ~= "" then home.greeting else "Home"
						end,
						id = "greeting",
						heading = 1,
						literal = true,
						grow = 1,
						basis = 0,
						min_w = 0,
						truncate = true,
						align = "left",
						text_size = "$type.28",
						weight = 700,
						letter_spacing = -0.5,
					},
					entries.view {},
				},
				filters(),
				ui.show(function()
					return #recent:get() > 0
				end, function()
					return ui.each(recent, tile, {
						id = "recent",
						grid = true,
						cols = 4,
						gap = 10,
						w_full = true,
						queries = COLUMNS,
						key = function(item: B.Card)
							return item.id
						end,
					})
				end),
			},
			ui.switch(state, {
				ready = function()
					return ui.each(shelves, function(one: B.Shelf, _index: any, live: State<any>)
						return shelf.Shelf {
							id = `shelf-{one.id}`,
							place = B.HOME,
							title = function()
								return live:get().title
							end,
							items = ui.computed(function()
								return live:get().items
							end),
							more = function()
								return live:get().more
							end,
							inset = INSET,
						}
					end, {
						w_full = true,
						gap = 16,
						key = function(one: B.Shelf)
							return one.id
						end,
					})
				end,
				loading = function()
					local tiles: any = { grid = true, cols = 4, gap = 10, w_full = true, px = INSET, opacity = skeleton.breath(), queries = COLUMNS }
					for i = 1, MOST do
						tiles[i] = ui.div { h = TILE, min_w = 0, rounded = 8, bg = "$app.well" }
					end
					-- Placed as what comes in for it.
					return ui.column {
						w_full = true,
						mt = -8,
						gap = 26,
						role = "status",
						label = "Loading",
						ui.div(tiles),
						ui.column { w_full = true, gap = 16, shelf.bones(INSET), shelf.bones(INSET) },
					}
				end,
				empty = function()
					return Note {
						icon = "home",
						title = "Nothing here yet",
						text = "What you play shows up here.",
						button = { label = "Search for something", on_click = nav.search },
					}
				end,
				error = function()
					return Note {
						icon = "warning",
						title = "Home did not load",
						text = function()
							local home = B.home:get()
							return if home and home.error then home.error else ""
						end,
						button = {
							id = "retry-home",
							label = "Try again",
							on_click = function()
								B.send("home_shown")
							end,
						},
					}
				end,
			}),
		},
	}
end)
