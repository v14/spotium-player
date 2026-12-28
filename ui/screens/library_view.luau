-- The library as one likes it: rows with covers, one line each, or covers
-- side by side, beside the page and over it (sidebar.luau, which brings its
-- usual rows itself).

local B = require("../bridge")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local account = require("./account")
local card = require("./card")
local drag = require("./drag")
local library = require("./library")
local many = require("./many")
local menus = require("./menus")
local mine = require("./mine")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local PlayingBars = require("./playing_bars")
local press = require("./press")
local row_look = require("../ds/row_look")
local skeleton = require("../ds/skeleton")

local M = {}

export type View = "list" | "compact" | "grid"

M.VIEWS = {
	{ view = "list", label = "List", icon = "list" },
	{ view = "compact", label = "Compact list", icon = "lines" },
	{ view = "grid", label = "Grid", icon = "grid" },
} :: { { view: View, label: string, icon: string } }

M.view = ui.persist("library-view", "list" :: View)
-- Which part of the library shows, and what is searched for in it.
M.part = ui.state("library-kind", "all" :: library.Kind)
M.text = ui.state("library-text", "")

-- Opens the library over the page, at one part of it.
function M.open(part: library.Kind)
	if part ~= M.part:peek() then
		M.text:set("")
		library.by:set("all")
		M.part:set(part)
	end
	library.read(part)
	nav.folders:set({})
	nav.lyrics:set(false)
	nav.library:set(true)
end

-- Opens a folder in the wide library, over the one that is open there.
function M.enter(id: string)
	M.text:set("")
	nav.folders:update(function(path)
		local out = table.clone(path)
		table.insert(out, id)
		return out
	end)
end

-- The arrow for the way an order runs.
function M.arrow(kind: library.Kind): string
	return if library.turned(kind) then "arrow" else "arrow-up"
end

M.ICONS = { artist = "person", show = "podcast", album = "disc" } :: { [string]: string }

function M.kind(item: library.Item): string
	return if item.uri == B.LIKED then "liked" elseif item.uri == B.LOCAL then "local" else item.uri:match("^spotify:(%a+):") or "playlist"
end

function M.line(item: library.Item): string
	if item.folder then
		return library.holds(item.id)
	elseif item.uri == B.LIKED then
		local name = B.session:get().name
		return if name then `Playlist · {name}` else "Playlist"
	elseif item.uri == B.LOCAL then
		return "Playlist · Your own files"
	elseif item.line then
		return item.line
	end
	return if item.owner then `Playlist · {item.owner}` else "Playlist"
end

-- Songs --------------------------------------------------------------------

-- Whether a row takes the songs that are over it: Liked Songs and one's own
-- playlists do.
function M.takes(item: library.Item, song: drag.Song): boolean
	if (song :: any).side then
		-- A playlist that is carried to another place, not a song.
		return false
	elseif item.uri == B.LIKED then
		return song.uri:find("^spotify:track:") ~= nil
	end
	local page = B.page:peek()
	return not item.folder and M.kind(item) == "playlist" and mine.has(item.uri) and not (song.row and page and page.uri == item.uri)
end

function M.drop(item: library.Item, song: drag.Song)
	many.drop(item.uri, song)
end

-- Plays what a row stands for, on its second press; the first has opened it.
function M.play(item: library.Item)
	local p = B.player:peek()
	if not (p and p.context == item.uri and p.playing) then
		now.toggle(item.uri, M.kind(item))
	end
end

-- What anything that stands for a part of the library does.
local function behave(item: library.Item, props: any): Node
	local landing = ui.use_state(false)
	local function open()
		nav.open(item.uri)
	end
	props.role = "button"
	props.label = `{item.name}, {M.line(item)}`
	props.pressed = function()
		return nav.current:get() == item.uri
	end
	props.focusable = true
	props.focus_on_press = false
	props.on_click = open
	props.on_double_click = function()
		M.play(item)
	end
	props.on_key = function(e: any): boolean?
		if e.key == "Enter" then
			open()
			return true
		end
		return nil
	end
	props.context_menu_style = Menu.style
	props.context_menu = function()
		return menus.place(item.uri, item.name, M.kind(item), item.image, true)
	end
	props.drop_when = function(song: any): boolean
		return M.takes(item, song)
	end
	props.on_drag_over = function()
		landing:set(true)
	end
	props.on_drag_leave = function()
		landing:set(false)
	end
	props.on_drop = function(song: any)
		landing:set(false)
		M.drop(item, song)
	end
	table.insert(props, ui.show(landing, function()
		return ui.div {
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			bottom = 0,
			rounded = 8,
			border = 2,
			border_color = "$accent",
			pointer_events = "none",
		}
	end))
	return ui.row(props)
end

local function playing(item: library.Item): () -> boolean
	return function()
		return now.context:get() == item.uri
	end
end

local function bars(item: library.Item): Node
	return ui.show(playing(item), function()
		return ui.div {
			shrink = 0,
			PlayingBars { size = 12 },
		}
	end)
end

function M.cover(item: library.Item, size: number, fluid: boolean?): Node
	local kind = M.kind(item)
	return Cover {
		src = function()
			return item.image
		end,
		size = size,
		fluid = fluid,
		rounded = if item.round then 200 else 6,
		icon = M.ICONS[kind],
		own = kind,
	}
end

local SLIM = 32

local function toggles(item: library.Item, folded: State<any>): (() -> (), () -> boolean)
	local function toggle()
		folded:update(function(shut)
			local out = table.clone(shut)
			out[item.id] = if shut[item.id] then nil else true
			return out
		end)
	end
	return toggle, function()
		return not folded:get()[item.id]
	end
end

-- What a press on a folder does: beside the page it folds, and in the wide
-- library it opens there, as in Spotify, where its caret folds it.
local function into(item: library.Item, toggle: () -> ()): () -> ()
	return function()
		if nav.library:peek() then
			M.enter(item.id)
		else
			toggle()
		end
	end
end
M.into = into

-- Over a folder's caret, in a `relative` box.
function M.caret(item: library.Item, toggle: () -> (), open: () -> boolean): Node
	return ui.show(nav.library, function()
		return ui.div {
			role = "button",
			label = function(): string
				return `{if open() then "Fold" else "Unfold"} {item.name}`
			end,
			focusable = true,
			focus_on_press = false,
			absolute = true,
			top = -6,
			bottom = -6,
			left = -6,
			right = -6,
			rounded = 8,
			hover = { bg = "$hover" },
			on_click = toggle,
			on_key = press(toggle),
		}
	end)
end

-- Says that a row was put first by hand.
local function pin(item: library.Item): Node
	return ui.show(function()
		return account.on("pins", if item.folder then item.id else item.uri) == true
	end, function()
		return ui.div { role = "img", label = "Pinned", shrink = 0, Icon { "pin-solid", size = 11, color = "$accent" } }
	end)
end

-- When it was added and played -------------------------------------------------

-- "3 Aug 2026", as short as it stays plain.
local function when(ms: number?): string
	if not ms or ms <= 0 then
		return ""
	end
	return ((os.date("%d %b %Y", ms // 1000) :: any):gsub("^0", ""))
end

-- Under these widths they go, the played one first.
local NARROW = ({ { max_width = 620, style = { hidden = true } } } :: any) :: { Query }
local NARROWER = ({ { max_width = 500, style = { hidden = true } } } :: any) :: { Query }

local adds = ui.computed(function(): boolean
	return library.knows(M.part:get(), "added")
end)
local plays = ui.computed(function(): boolean
	return library.knows(M.part:get(), "played")
end)
-- As wide as they will be, from the start, so that they keep still while
-- the library grows.
local function along(): number
	return math.clamp(math.floor(panes.wide:get() * 0.18), 108, 220)
end

local function cell(row: State<any>, what: string, queries: { Query }): Node
	return ui.text {
		function(): string
			return when(row:get()[what])
		end,
		literal = true,
		w = along,
		shrink = 0,
		truncate = true,
		align = "left",
		text_size = "$type.13",
		color = "$text.secondary",
		queries = queries,
		hidden = false,
	}
end

-- At the end of a row, while the library is wide.
function M.times(row: State<any>): Node
	return ui.show(nav.library, function()
		return ui.row {
			shrink = 0,
			gap = 12,
			items = "center",
			ui.show(adds, function()
				return cell(row, "added", NARROWER)
			end),
			ui.show(plays, function()
				return cell(row, "played", NARROW)
			end),
		}
	end)
end

-- What stands over the rows; pressed, they go by it.
local LABELS = 30

local function label(words: string, by: library.Order, look: any): Node
	local function sort()
		library.set_order(M.part:peek(), by)
	end
	local function on(): boolean
		return library.order(M.part:get()) == by
	end
	look.role = "button"
	look.label = `Sort by {words:lower()}`
	look.description = function(): string
		return if on() then library.way(M.part:get()) else ""
	end
	look.focusable = true
	look.focus_on_press = false
	look.pressed = on
	look.gap = 4
	look.items = "center"
	look.color = function(): any
		return if on() then "$text.primary" else "$text.secondary"
	end
	look.hover = { color = "$text.primary" }
	look.on_click = sort
	look.on_key = press(sort)
	look[1] = ui.text { words, min_w = 0, truncate = true, text_size = "$type.12.5" }
	look[2] = ui.show(on, function()
		return Icon {
			function(): string
				return M.arrow(M.part:get())
			end,
			size = 13,
			color = "$accent",
		}
	end)
	return ui.row(look)
end

-- `pl`, `pr`: how far in the rows' covers and their ends are.
function M.labels(pl: number, pr: number): Node
	local there = ui.computed(function(): boolean
		return nav.library:get() and M.view:get() ~= "grid"
	end)
	return ui.div {
		w_full = true,
		shrink = 0,
		overflow = "hidden",
		h = ui.tween(there, { from = 0, to = LABELS, duration = motion.ms(motion.SLOW), ease = motion.OUT }),
		invisible = function()
			return not there:get()
		end,
		ui.row {
			id = "library-labels",
			role = "group",
			label = "Sort by",
			w_full = true,
			h = LABELS,
			pl = pl,
			pr = pr,
			gap = 12,
			items = "center",
			label("Title", "name", { grow = 1, basis = 0, min_w = 0 }),
			ui.show(adds, function()
				return label("Date added", "added", { w = along, shrink = 0, queries = NARROWER, hidden = false })
			end),
			ui.show(plays, function()
				return label("Played", "recent", { w = along, shrink = 0, queries = NARROW, hidden = false })
			end),
		},
	}
end

-- One line each ----------------------------------------------------------------

-- The end of a row of one line. The wide library has room for its second one
-- there, as wide in every row however far in the row is.
local function ends(row: State<any>, marks: { () -> Node }): { Node }
	local out: { Node } = {
		ui.show(nav.library, function()
			local look: any = {
				w = function(): number
					return math.floor(panes.wide:get() * 0.26)
				end,
				shrink = 0,
				gap = 8,
				items = "center",
				queries = NARROWER,
				hidden = false,
				ui.text {
					function(): string
						return M.line(row:get())
					end,
					literal = true,
					grow = 1,
					basis = 0,
					min_w = 0,
					truncate = true,
					align = "left",
					text_size = "$type.13",
					color = "$text.secondary",
				},
			}
			for _, mark in marks do
				table.insert(look, mark())
			end
			return ui.row(look)
		end),
	}
	for _, mark in marks do
		out[#out + 1] = ui.show(function()
			return not nav.library:get()
		end, mark)
	end
	out[#out + 1] = M.times(row)
	return out
end

local function slim(item: library.Item, folded: State<any>, row: State<any>): Node
	if item.waiting then
		return ui.row {
			label = "Loading",
			w_full = true,
			h = SLIM,
			px = 10,
			items = "center",
			opacity = skeleton.breath(),
			skeleton.bar { w = 120, h = 9 },
		}
	end
	local function pl(): number
		return 10 + (if M.text:get() ~= "" then 0 else row:get().depth * 14)
	end
	local name = ui.text {
		function(): string
			return row:get().name
		end,
		literal = true,
		grow = 3,
		basis = 0,
		min_w = 0,
		truncate = true,
		align = "left",
		text_size = "$type.13.5",
		color = if item.folder
			then "$text.primary"
			else function()
				return if now.context:get() == item.uri then "$accent" else "$text.primary"
			end,
	}
	if item.folder then
		local toggle, open = toggles(item, folded)
		local act = into(item, toggle)
		return ui.row {
			role = "button",
			label = item.name,
			expanded = open,
			focusable = true,
			focus_on_press = false,
			w_full = true,
			h = SLIM,
			pl = pl,
			pr = 10,
			gap = 8,
			items = "center",
			variants = row_look,
			on_click = act,
			on_key = press(act),
			context_menu_style = Menu.style,
			context_menu = function()
				return menus.folder(item)
			end,
			Icon { "folder", size = 15, color = "$text.secondary" },
			name,
			ends(row, {
				function()
					return pin(item)
				end,
				function()
					return ui.div {
						shrink = 0,
						relative = true,
						ui.div {
							rotate = function()
								return if open() then 90 else 0
							end,
							Icon { "caret", size = 14, color = "$text.secondary" },
						},
						M.caret(item, toggle, open),
					}
				end,
			}),
		}
	end
	return behave(item, {
		w_full = true,
		h = SLIM,
		pl = pl,
		pr = 10,
		gap = 8,
		items = "center",
		variants = row_look {
			on = function()
				return nav.current:get() == item.uri
			end,
		},
		name,
		ends(row, {
			function()
				return pin(item)
			end,
			function()
				return bars(item)
			end,
		}),
	})
end

-- Covers side by side --------------------------------------------------------

export type Chunk = { id: string, items: { library.Item } }

-- `items`, `cols` at a time. A row is another one when what stands in it is.
function M.chunks(items: { library.Item }, cols: number): { Chunk }
	local out: { Chunk } = {}
	for i = 1, #items, cols do
		local some = table.move(items, i, math.min(i + cols - 1, #items), 1, {})
		local ids = {}
		for k, item in some do
			ids[k] = item.id
		end
		out[#out + 1] = { id = `{cols} {table.concat(ids, " ")}`, items = some }
	end
	return out
end

local PAD, UNDER = 6, 23

-- As tall as `n` rows of covers are, each its own height, for a list.
function M.heights(n: number, tall: number): { number }
	return table.create(n, tall)
end

-- What fills a row that has no more to show.
function M.fill(out: any, n: number, cols: number)
	for _ = n + 1, cols do
		table.insert(out, ui.div { grow = 1, basis = 0, min_w = 0 })
	end
end

local function tile(item: library.Item, folded: State<any>): Node
	if item.waiting then
		return ui.column {
			label = "Loading",
			w_full = true,
			p = PAD,
			gap = 8,
			opacity = skeleton.breath(),
			ui.div { w_full = true, aspect = 1, rounded = 6, bg = "$app.well" },
			skeleton.bar { w = "60%", h = 8 },
		}
	end
	local name = ui.text {
		item.name,
		literal = true,
		w_full = true,
		truncate = true,
		align = "left",
		text_size = "$type.12.5",
		line_height = "$line.17",
		weight = 500,
		color = if item.folder
			then "$text.primary"
			else function()
				return if now.context:get() == item.uri then "$accent" else "$text.primary"
			end,
	}
	if item.folder then
		local toggle, open = toggles(item, folded)
		return ui.column {
			role = "button",
			label = item.name,
			expanded = open,
			focusable = true,
			focus_on_press = false,
			w_full = true,
			p = PAD,
			gap = 6,
			variants = row_look,
			on_click = toggle,
			on_key = press(toggle),
			context_menu_style = Menu.style,
			context_menu = function()
				return menus.folder(item)
			end,
			ui.row {
				w_full = true,
				aspect = 1,
				items = "center",
				justify = "center",
				rounded = 6,
				bg = "$app.well",
				color = "$text.secondary",
				Icon { "folder", size = 26 },
			},
			name,
		}
	end
	return behave(item, {
		direction = "column",
		items = "stretch",
		w_full = true,
		p = PAD,
		gap = 6,
		tooltip = item.name,
		tooltip_delay = 700,
		variants = row_look {
			on = function()
				return nav.current:get() == item.uri
			end,
		},
		M.cover(item, 110, true),
		name,
	})
end

-- Over the page there is room for whole cards.
local GAP = 4
-- A card's words under its cover.
local WORDS = 48

local function to_card(item: library.Item): B.Card
	return {
		id = item.id,
		uri = item.uri,
		title = item.name,
		subtitle = if item.line == "" then nil else M.line(item),
		image = item.image,
		round = item.round,
		kind = M.kind(item),
		saved = true,
	} :: any
end

local function bones(): Node
	return ui.column {
		w_full = true,
		p = card.PAD,
		gap = 14,
		label = "Loading",
		opacity = skeleton.breath(),
		ui.div { w_full = true, aspect = 1, rounded = if M.part:peek() == "artists" then 200 else 7, bg = "$app.well" },
		skeleton.bar { w = "70%", h = 10 },
	}
end

local function folder_card(item: library.Item): Node
	local function enter()
		M.enter(item.id)
	end
	local function words(read: string | () -> string, size: string, color: string, weight: number?): Node
		return ui.text { read :: any, literal = true, w_full = true, truncate = true, align = "left", text_size = size, color = color, weight = weight }
	end
	return ui.column {
		role = "button",
		label = function(): string
			return `{item.name}, {library.holds(item.id)}`
		end,
		focusable = true,
		focus_on_press = false,
		w_full = true,
		p = card.PAD,
		gap = 10,
		rounded = 10,
		hover = { bg = "$hover" },
		on_click = enter,
		on_key = press(enter),
		context_menu_style = Menu.style,
		context_menu = function()
			return menus.folder(item)
		end,
		ui.row {
			w_full = true,
			aspect = 1,
			items = "center",
			justify = "center",
			rounded = 7,
			bg = "$app.well",
			color = "$text.secondary",
			Icon { "folder", size = 48 },
		},
		ui.column {
			w_full = true,
			gap = 3,
			words(item.name, "$type.14", "$text.primary", 500),
			words(function()
				return library.holds(item.id)
			end, "$type.13", "$text.secondary"),
		},
	}
end

local function whole(item: library.Item): Node
	if item.waiting then
		return bones()
	elseif item.folder then
		return folder_card(item)
	end
	local it = to_card(item)
	return card.view(it, ui.use_state(it) :: any, true)
end

export type Props = {
	id: string,
	label: () -> string,
	items: State<{ library.Item }>,
	-- How wide the sidebar is beside the page, and the room at its sides.
	width: State<number>,
	pad: number,
	folded: State<any>,
	-- Its rows with covers, as the sidebar draws them.
	tall: () -> Node,
}

-- The sidebar's list, as it was chosen, in the view that scrolls around it.
-- Narrowed to covers it is always the usual one.
function M.list(props: Props): Node
	return ui.switch(function(): string
		if panes.compact:get() then
			return "list"
		end
		local view = M.view:get()
		return if view == "grid" and nav.library:get() then "cards" else view
	end, {
		list = props.tall,
		compact = function()
			return ui.list {
				id = props.id,
				label = props.label,
				w_full = true,
				px = props.pad,
				data = props.items,
				key = "id",
				height = SLIM,
				virtualize = "ancestor",
				row = function(item: library.Item, _index, row): Node
					return slim(item, props.folded, row)
				end,
			}
		end,
		-- As wide as they will be from the start: the library's edge uncovers
		-- them as it grows, and none of them moves.
		cards = function()
			local function room(): number
				return panes.wide:get() - 2 * props.pad
			end
			local cols = ui.computed(function(): number
				return math.max(2, (room() + GAP) // (card.WIDTH + GAP))
			end)
			local rows = ui.computed(function(): { Chunk }
				return M.chunks(props.items:get(), cols:get())
			end)
			return ui.list {
				id = props.id,
				label = props.label,
				w = panes.wide,
				px = props.pad,
				data = rows,
				key = "id",
				heights = function()
					local n = cols:get()
					return M.heights(rows:len(), math.floor((room() - (n - 1) * GAP) / n) + WORDS + GAP)
				end,
				virtualize = "ancestor",
				row = function(chunk: Chunk, _index): Node
					local out: any = { w_full = true, gap = GAP, items = "start" }
					for i, item in chunk.items do
						out[i] = ui.div { grow = 1, basis = 0, min_w = 0, whole(item) }
					end
					M.fill(out, #chunk.items, cols:peek())
					return ui.row(out)
				end,
			}
		end,
		grid = function()
			-- It keeps to that width while the library shrinks back to it.
			local cols = ui.computed(function(): number
				return math.clamp((props.width:get() - 2 * props.pad) // 104, 2, 4)
			end)
			local rows = ui.computed(function(): { Chunk }
				return M.chunks(props.items:get(), cols:get())
			end)
			return ui.list {
				id = props.id,
				label = props.label,
				w = props.width,
				px = props.pad,
				data = rows,
				key = "id",
				heights = function()
					return M.heights(rows:len(), math.ceil((props.width:get() - 2 * props.pad) / cols:get()) + UNDER)
				end,
				virtualize = "ancestor",
				row = function(chunk: Chunk, _index): Node
					local out: any = { w_full = true, items = "start" }
					for i, item in chunk.items do
						out[i] = ui.div { grow = 1, basis = 0, min_w = 0, tile(item, props.folded) }
					end
					M.fill(out, #chunk.items, cols:peek())
					return ui.row(out)
				end,
			}
		end,
	})
end

-- What chooses it -------------------------------------------------------------

function M.heading(words: string): Node
	return ui.text { words, px = 9, pt = 6, pb = 4, text_size = 11.5, weight = 600, color = "$text.tertiary" }
end

-- The orders a kind can be put in, for a menu. The chosen one has an arrow
-- for the way it runs, and turns round when it is chosen again.
function M.order_lines(out: { Node }, kind: library.Kind)
	table.insert(out, M.heading("Sort by"))
	for _, one in library.ORDERS do
		if library.can(kind, one.by) then
			local on = library.order(kind) == one.by
			table.insert(out, MenuItem {
				label = one.label,
				checked = on,
				mark = if on and library.turns(one.by) then { icon = M.arrow(kind), says = library.way(kind) } else nil,
				on_click = function()
					library.set_order(kind, one.by)
				end,
			})
		end
	end
end

-- The lines after the sidebar's orders: how they look.
function M.lines(): { Node }
	local out: { Node } = { Menu.line(), M.heading("View as") }
	for _, one in M.VIEWS do
		table.insert(out, MenuItem {
			label = one.label,
			icon = one.icon,
			checked = M.view:peek() == one.view,
			on_click = function()
				M.view:set(one.view)
			end,
		})
	end
	return out
end

-- Grows the library over the page, and back.
function M.expand(): Node
	return IconButton {
		id = "expand-library",
		icon = function()
			return if nav.library:get() then "full-screen-exit" else "expand"
		end,
		label = function()
			return if nav.library:get() then "Minimize Your Library" else "Expand Your Library"
		end,
		size = 32,
		glyph = 16,
		on_click = function()
			nav.lyrics:set(false)
			nav.library:set(not nav.library:peek())
		end,
	}
end

return M
