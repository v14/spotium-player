-- Your Library: the listener's playlists, their folders folding, and the
-- saved albums, artists and podcasts. It narrows to covers, which stay where they are
-- while the words go, and grows over the page, where it says more of each and
-- opens the folders.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local Note = require("../ds/note")
local account = require("./account")
local arrange = require("./arrange")
local create = require("./create")
local drag = require("./drag")
local library = require("./library")
local library_chips = require("./library_chips")
local library_view = require("./library_view")
local menus = require("./menus")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local panes = require("./panes")
local PlayingBars = require("./playing_bars")
local row_look = require("../ds/row_look")
local scrollbar = require("../ds/scrollbar")
local Skeleton = require("../ds/skeleton")

local ROW, COVER = 56, 40
local PAD, INSET = 8, 8
local HEAD, TOOLS, KINDS = 52, 40, 42

local folded = ui.persist("folded", {} :: { [string]: boolean })
local text, kind = library_view.text, library_view.part
local wide = nav.library

local function about(): library.About
	return library.about(kind:get())
end

local compact = panes.compact

-- The folder that is open in the wide library.
local function inside(): string?
	local path = nav.folders:get()
	return path[#path]
end
local function its_name(): string?
	local id = inside()
	if id then
		for _, item in B.playlists:get() do
			if item.id == id then
				return item.name
			end
		end
	end
	return nil
end

-- The rows to show: what matches the search, or all but those inside a
-- folded folder. Of an open folder, what is in it.
local shown = ui.computed(function(): { library.Item }
	local find, what, id = text:get(), kind:get(), inside()
	if find ~= "" then
		local found = library.find(find, what)
		if id then
			local held: { [string]: boolean } = {}
			for _, item in library.inside(library.items(what), id) or {} do
				held[item.id] = true
			end
			local all = found
			found = {}
			for _, item in all do
				if held[item.id] then
					table.insert(found, item)
				end
			end
		end
		return library.sorted(if what == "playlists" then library.whose(found, library.by:get()) else found, library.order(what), library.turned(what))
	end
	local items = library.arranged(what, library.items(what))
	if id then
		items = library.inside(items, id) or {}
	end
	-- Side by side a folder can't unfold: it opens.
	local cards = wide:get() and library_view.view:get() == "grid"
	local shut = folded:get()
	local out: { library.Item } = {}
	local under: number? = nil
	for _, item in items do
		if under == nil or item.depth <= under then
			under = nil
			table.insert(out, item)
			if item.folder and (cards or shut[item.id]) then
				under = item.depth
			end
		end
	end
	return out
end)

-- Rows can be put in order by hand while they lie as Spotify has them.
local function arranges(): boolean
	return account.can("folders") and inside() == nil and kind:get() == "playlists" and library.order("playlists") == "custom" and text:get() == "" and library.by:get() == "all"
end

local function pinned(item: library.Item): boolean
	return account.on("pins", if item.folder then item.id else item.uri) == true
end

local function on_enter(act: () -> ()): (e: any) -> boolean?
	return function(e)
		if e.key == "Enter" then
			act()
			return true
		end
		return nil
	end
end

-- What goes while only the covers show.
local function words(): any
	return ui.tween(compact, { from = 1, to = 0, duration = motion.ms(motion.FAST) })
end

-- How far in a row's words start, as deep as it lies now: a row is built
-- once, and the folders may only be known after it.
local STEP, DEEPEST = 16, 5
local function inner(row: State<any>): number
	return if text:get() ~= "" then INSET else INSET + math.min(row:get().depth, DEEPEST) * STEP
end

-- The room before a row's cover. While only covers show they all stand in
-- one column.
local function indent(row: State<any>): any
	return ui.tween(ui.computed(function(): number
		return if compact:get() then INSET else inner(row)
	end), { duration = motion.ms(motion.SLOW), ease = motion.OUT })
end

local function lines(item: library.Item, row: State<any>, second: () -> string, playing: (() -> boolean)?): Node
	return ui.column {
		grow = 1,
		basis = 0,
		min_w = 1,
		gap = 2,
		opacity = words(),
		ui.text {
			function()
				return row:get().name
			end,
			literal = true,
			w_full = true,
			text_size = "$type.13.5",
			weight = 500,
			truncate = true,
			align = "left",
			color = function()
				return if playing and playing() then "$accent" else "$text.primary"
			end,
		},
		ui.row {
			w_full = true,
			gap = 5,
			items = "center",
			ui.show(function()
				return pinned(item)
			end, function()
				return ui.div { role = "img", label = "Pinned", shrink = 0, Icon { "pin-solid", size = 11, color = "$accent" } }
			end),
			ui.text {
				second,
				literal = true,
				grow = 1,
				basis = 0,
				min_w = 1,
				text_size = "$type.12",
				color = "$text.secondary",
				truncate = true,
				align = "left",
			},
		},
	}
end

-- A row that can be put in order: carried from, and landed on. What else it
-- takes is `song`'s.
type Song = { takes: (song: drag.Song) -> boolean, over: () -> (), leave: () -> (), drop: (song: drag.Song) -> () }
local function in_order_by_hand(props: any, item: library.Item, row: State<any>, open: (() -> boolean)?, song: Song?)
	local id = item.id
	-- Both stand on their own: they come from no list one could order.
	local fixed = item.uri == B.LIKED or item.uri == B.LOCAL
	local function is_open(): boolean
		return open ~= nil and open()
	end
	if not fixed then
		props.on_drag = function(): any
			return if arranges() then arrange.carry(row:peek()) else nil
		end
		props.drag_preview = drag.preview
		props.drag_preview_anchor = { 0, 0 }
		props.drag_preview_offset = { 12, 10 }
		props.on_drag_end = arrange.over_all
	end
	props.drop_when = function(what: any): boolean
		if arrange.is(what) then
			-- A pinned row lies where its pin puts it.
			return not fixed and not pinned(item) and arranges() and arrange.takes(what, id)
		end
		return song ~= nil and song.takes(what)
	end
	props.on_drag_over = function(what: any, e: any)
		if arrange.is(what) then
			arrange.over(id, item.folder, is_open(), e)
		elseif song then
			song.over()
		end
	end
	props.on_drag_leave = function()
		arrange.leave(id)
		if song then
			song.leave()
		end
	end
	props.on_drop = function(what: any, e: any)
		if arrange.is(what) then
			arrange.drop(what, id, item.folder, is_open(), e)
		elseif song then
			song.drop(what)
		end
	end
	table.insert(props, arrange.line(id, function()
		return inner(row)
	end))
end

local function ring(on: () -> boolean): Node
	return ui.show(on, function()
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
	end)
end

-- Only the cover shows, so resting on it says the name.
local function named(row: State<any>): Node
	return ui.show(compact, function()
		return ui.div {
			absolute = true,
			top = 0,
			bottom = 0,
			left = 0,
			right = 0,
			tooltip = row:peek().name,
			tooltip_placement = { side = "right", offset = 10 },
		}
	end)
end

local function folder(item: library.Item, row: State<any>): Node
	local function toggle()
		folded:update(function(shut)
			local out = table.clone(shut)
			out[item.id] = if shut[item.id] then nil else true
			return out
		end)
	end
	local open = ui.computed(function()
		return not folded:get()[item.id]
	end)
	local act = library_view.into(item, toggle)
	local props: any = {
		role = "button",
		label = function()
			return row:get().name
		end,
		expanded = open,
		focusable = true,
		focus_on_press = false,
		w_full = true,
		h = ROW,
		pl = indent(row),
		pr = 10,
		gap = 12,
		items = "center",
		variants = row_look,
		on_click = act,
		on_key = on_enter(act),
		context_menu_style = Menu.style,
		context_menu = function()
			return menus.folder(row:peek())
		end,
		-- Resting on a folded one opens it.
		on_drag_spring = function(what: any): boolean
			if arrange.is(what) and not open:peek() then
				toggle()
				return true
			end
			return false
		end,
		ring(function()
			return arrange.lands_in(item.id)
		end),
		ui.row {
			w = COVER,
			h = COVER,
			shrink = 0,
			items = "center",
			justify = "center",
			rounded = 6,
			bg = "$app.well",
			color = "$text.secondary",
			Icon { "folder", size = 19 },
		},
		lines(item, row, function()
			return library.holds(item.id)
		end),
		ui.div {
			shrink = 0,
			relative = true,
			ui.row {
				w = 18,
				h = 18,
				items = "center",
				justify = "center",
				opacity = words(),
				rotate = ui.tween(open, { from = 0, to = 90, duration = motion.ms(motion.BASE), ease = motion.OUT }),
				Icon { "caret", size = 18, color = "$text.secondary" },
			},
			library_view.caret(item, toggle, function()
				return open:get()
			end),
		},
		library_view.times(row),
		named(row),
	}
	in_order_by_hand(props, item, row, function()
		return open:peek()
	end)
	return ui.row(props)
end

-- The place of one that is on its way.
local function skeleton(item: library.Item): Node
	return ui.row {
		label = "Loading",
		w_full = true,
		h = ROW,
		pl = INSET,
		gap = 12,
		items = "center",
		opacity = Skeleton.breath(),
		Skeleton.bar { w = COVER, h = COVER, rounded = if kind:peek() == "artists" then COVER / 2 else 6 },
		ui.column {
			gap = 8,
			opacity = words(),
			Skeleton.bar { w = 92 + (#item.id * 37 + (tonumber(item.id:sub(-1)) or 0) * 29) % 60, h = 10 },
			Skeleton.bar { w = 64, h = 8 },
		},
	}
end

-- Over a cover while the pointer is on its row: plays it, or stops it.
local function play_over(item: library.Item, row: State<any>, over: State<boolean>): Node
	local function sounds(): boolean
		return now.context:get() == item.uri and now.playing:get()
	end
	return ui.show(function()
		return over:get() and not compact:get()
	end, function()
		return ui.row {
			role = "button",
			label = function()
				return `{if sounds() then "Pause" else "Play"} {row:get().name}`
			end,
			-- With the keyboard a row plays from its menu.
			focusable = false,
			w = COVER,
			h = COVER,
			items = "center",
			justify = "center",
			rounded = if item.round then COVER / 2 else 6,
			bg = "#00000080",
			on_click = function()
				now.toggle(item.uri, library_view.kind(item))
			end,
			Icon {
				function(): string
					return if sounds() then "pause" else "play"
				end,
				size = 18,
				color = "#ffffff",
			},
		}
	end)
end

local function playlist(item: library.Item, row: State<any>): Node
	local over = ui.use_state(false)
	local function open()
		nav.open(item.uri)
	end
	local function here(): boolean
		return nav.current:get() == item.uri
	end
	local function playing(): boolean
		return now.context:get() == item.uri
	end
	local is = library_view.kind(item)
	-- A song can be let go on Liked Songs and on one's own playlists.
	local landing = ui.use_state(false)
	local function takes(song: drag.Song): boolean
		return library_view.takes(item, song)
	end
	local props: any = {
		id = if is == "liked" then "liked" elseif is == "local" then "local-files" else nil,
		role = "button",
		label = function()
			return row:get().name
		end,
		pressed = here,
		focusable = true,
		focus_on_press = false,
		w_full = true,
		h = ROW,
		pl = indent(row),
		pr = 10,
		gap = 12,
		items = "center",
		variants = row_look { on = here },
		on_click = open,
		on_double_click = function()
			library_view.play(item)
		end,
		on_hover = function(on)
			over:set(on)
		end,
		on_key = on_enter(open),
		context_menu_style = Menu.style,
		context_menu = function()
			local live: library.Item = row:peek()
			return menus.place(item.uri, live.name, is, live.image, true)
		end,
		ring(function()
			return landing:get()
		end),
		ui.overlay {
			w = COVER,
			h = COVER,
			shrink = 0,
			Cover {
				src = function()
					return row:get().image
				end,
				size = COVER,
				rounded = if item.round then COVER / 2 else 6,
				icon = library_view.ICONS[is],
				own = is,
			},
			play_over(item, row, over),
		},
		lines(item, row, function()
			return library_view.line(row:get())
		end, playing),
		ui.show(playing, function()
			return ui.div {
				shrink = 0,
				opacity = words(),
				PlayingBars { size = 13 },
			}
		end),
		library_view.times(row),
		named(row),
	}
	in_order_by_hand(props, item, row, nil, {
		takes = takes,
		over = function()
			landing:set(true)
		end,
		leave = function()
			landing:set(false)
		end,
		drop = function(song)
			landing:set(false)
			library_view.drop(item, song)
		end,
	})
	return ui.row(props)
end

-- `over`: the pointer is on the library. Its button to fold it shows then,
-- and while the keyboard is on it, as Spotify's does. Over the page there is
-- nothing to fold, and an open folder has its name here.
local function head(over: State<boolean>): Node
	local reached = ui.use_state(false)
	local folds = ui.computed(function(): boolean
		return not wide:get() and (compact:get() or over:get() or reached:get())
	end)
	local deep = ui.computed(function(): boolean
		return inside() ~= nil
	end)
	local more = ui.use_state(false)
	local function lines_(): { Node }
		local id, name = inside(), its_name()
		return if id and name then menus.folder { id = id, name = name } or {} else {}
	end
	return ui.row {
		w_full = true,
		h = HEAD,
		px = PAD + INSET,
		shrink = 0,
		items = "center",
		ui.div {
			shrink = 0,
			overflow = "hidden",
			h = COVER,
			w = ui.tween(folds, { from = 1, to = COVER, duration = motion.ms(motion.BASE), ease = motion.OUT }),
			opacity = ui.tween(folds, { from = 0, to = 1, duration = motion.ms(motion.BASE) }),
			invisible = wide,
			IconButton {
				id = "fold-library",
				icon = "library",
				label = function()
					return if compact:get() then "Open Your Library" else "Collapse Your Library"
				end,
				size = COVER,
				glyph = 21,
				on_click = panes.toggle_library,
				on_focus = function()
					reached:set(true)
				end,
				on_blur = function()
					reached:set(false)
				end,
			},
		},
		ui.show(deep, function()
			return ui.div {
				shrink = 0,
				ml = -8,
				mr = 4,
				IconButton { id = "library-folder-back", icon = "chevron-left", label = "Back to Your Library", size = 32, glyph = 18, on_click = nav.library_back },
			}
		end),
		ui.text {
			function(): string
				return its_name() or "Your Library"
			end,
			literal = true,
			heading = 2,
			grow = 1,
			basis = 0,
			min_w = 0,
			align = "left",
			ml = ui.tween(folds, { from = 0, to = 6, duration = motion.ms(motion.BASE), ease = motion.OUT }),
			truncate = true,
			text_size = "$type.15",
			weight = 650,
			opacity = words(),
		},
		ui.show(function()
			local id = inside()
			return id ~= nil and (account.can("folders") or account.on("pins", id) == true or account.pinnable(id))
		end, function()
			return ui.div {
				shrink = 0,
				mr = 4,
				Menu.menu {
					open = more,
					label = "Folder",
					anchor = IconButton { id = "library-folder-more", icon = "more", label = "More about this folder", size = 32, on_click = function()
						more:set(not more:peek())
					end },
					lines = lines_,
				},
			}
		end),
		-- Until the app can make one there is nothing to press.
		ui.show(library.more, function()
			return ui.div {
				shrink = 0,
				rounded = 16,
				overflow = "hidden",
				bg = "$app.quiet",
				opacity = words(),
				invisible = compact,
				create.button {},
			}
		end),
		ui.div { shrink = 0, ml = 4, mr = -6, opacity = words(), invisible = compact, library_view.expand() },
	}
end

-- Folded, the plus stands under the button that opens the library.
local function small_plus(): Node
	local there = ui.computed(function(): boolean
		return library.more:get() and compact:get()
	end)
	return ui.div {
		w_full = true,
		shrink = 0,
		overflow = "hidden",
		h = ui.tween(there, { from = 0, to = COVER, duration = motion.ms(motion.SLOW), ease = motion.OUT }),
		invisible = function()
			return not there:get()
		end,
		ui.div {
			ml = PAD + INSET + (COVER - 32) / 2,
			w = 32,
			rounded = 16,
			overflow = "hidden",
			bg = "$app.quiet",
			create.button { name = "new-playlist-folded" },
		},
	}
end

-- Which kind the list shows. They are there when the app can read more than
-- the playlists. Over the page the search and the order stand beside them.
local function kinds(tools: () -> Node): Node
	local open = ui.computed(function(): boolean
		return wide:get() or (library.more:get() and not compact:get())
	end)
	local ready = ui.computed(function(): boolean
		return B.session:get().status == "ready"
	end)
	ui.effect(function()
		if ready:get() then
			library.more:set(library.read("all"))
		else
			kind:set("all")
			library.by:set("all")
			text:set("")
		end
	end)
	return ui.div {
		w_full = true,
		shrink = 0,
		overflow = "hidden",
		h = ui.tween(open, { from = 0, to = KINDS, duration = motion.ms(motion.SLOW), ease = motion.OUT }),
		opacity = words(),
		invisible = function()
			return not open:get()
		end,
		ui.row {
			w_full = true,
			h = KINDS - 6,
			items = "center",
			ui.div {
				grow = 1,
				basis = 0,
				min_w = 0,
				invisible = function()
					return not library.more:get()
				end,
				library_chips {
					name = "library-kinds",
					prefix = "kind-",
					kind = kind,
					choose = function(what)
						kind:set(what)
						if what ~= "all" and what ~= "playlists" then
							library.read(what)
						end
					end,
					h = KINDS - 6,
					px = PAD + INSET,
					chip = 30,
					gap = 8,
				},
			},
			ui.show(wide, tools),
		},
	}
end

-- Where they are beside the chips there is room to show the field as one.
local Tools = ui.component(function(props: { beside: boolean }): Node
	local field: any = ui.ref()
	local used = ui.use_state(text:peek() ~= "")
	local sorting = ui.use_state(false)
	local function name(): string
		return library.order_name(kind:get())
	end
	local function hint(): string
		return about().find
	end
	local width: any = "100%"
	if props.beside then
		width = function(): number
			return if panes.wide:get() >= 800 then 340 else 230
		end
	end
	return ui.row {
		w = width,
		shrink = 0,
		h = TOOLS - 6,
		pl = if props.beside then 0 else PAD + INSET,
		pr = PAD,
		gap = 8,
		items = "center",
		ui.row {
			role = "group",
			label = hint,
			focusable = false,
			grow = 1,
			basis = 0,
			min_w = 0,
			h = 32,
			pl = 9,
			pr = 3,
			gap = 8,
			items = "center",
			rounded = 8,
			bg = function()
				return if props.beside or used:get() then "$app.field" else "transparent"
			end,
			hover = { bg = "$app.field.hover" },
			cursor = "text",
			on_click = function()
				field:get():focus()
			end,
			Icon { "search", size = 15, color = "$text.secondary" },
			ui.input {
				id = "library-search",
				ref = field,
				label = hint,
				placeholder = "Search",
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
				on_focus = function()
					used:set(true)
				end,
				on_blur = function()
					used:set(text:peek() ~= "")
				end,
				on_key = function(e)
					if e.key == "Escape" then
						if text:peek() == "" then
							field:get():blur()
							used:set(false)
						else
							text:set("")
						end
						return true
					elseif e.key == "Enter" and text:peek() ~= "" then
						local first = shown:peek()[1]
						if first and not first.waiting then
							nav.open(first.uri)
						end
						return true
					end
					return nil
				end,
			},
			IconButton {
				id = "library-search-clear",
				icon = "close",
				label = "Clear the search",
				size = 24,
				glyph = 13,
				tooltip = false,
				invisible = function()
					return text:get() == ""
				end,
				on_click = function()
					text:set("")
					field:get():focus()
				end,
			},
		},
		Menu.menu {
			open = sorting,
			label = "Sort by",
			w = 190,
			anchor = ui.row {
				id = "library-sort",
				role = "button",
				label = function()
					return `Sort by: {name()}`
				end,
				description = function()
					return library.way(kind:get())
				end,
				focusable = true,
				focus_on_press = false,
				h = 32,
				px = 8,
				gap = 7,
				items = "center",
				rounded = 8,
				color = "$text.secondary",
				hover = { bg = "$hover", color = "$text.primary" },
				on_click = ui.toggle(sorting),
				on_key = on_enter(function()
					sorting:set(true)
				end),
				ui.text { name, text_size = "$type.13", hidden = false, queries = { { max_width = 264, style = { hidden = true } } } },
				Icon { "sort", size = 16 },
			},
			lines = function()
				local out: { Node } = {}
				library_view.order_lines(out, kind:peek())
				for _, line in library_view.lines() do
					table.insert(out, line)
				end
				return out
			end,
		},
	}
end)

-- Beside the page they stand over the rows, and scroll with them.
local function tools_over(): Node
	local there = ui.computed(function(): boolean
		return not (compact:get() or wide:get())
	end)
	return ui.div {
		w_full = true,
		shrink = 0,
		overflow = "hidden",
		h = ui.tween(there, { from = 0, to = TOOLS, duration = motion.ms(motion.SLOW), ease = motion.OUT }),
		opacity = words(),
		invisible = function()
			return not there:get()
		end,
		ui.show(function()
			return not wide:get()
		end, function()
			return Tools { beside = false }
		end),
	}
end

local function nothing(title: () -> string, words_: string | () -> string): Node
	return ui.column {
		w_full = true,
		px = 20,
		pt = 24,
		gap = 4,
		opacity = words(),
		ui.text { title, literal = true, w_full = true, wrap = true, align = "center", text_size = "$type.13", weight = 600 },
		ui.text { words_ :: any, w_full = true, wrap = true, align = "center", text_size = "$type.12", color = "$text.secondary" },
	}
end

return function(edge: panes.Library): Node
	local view: any = ui.ref()
	local offset = ui.use_state(0)
	local over = ui.use_state(false)
	drag.scrolls(arrange.LIST, view, offset, 0)
	-- With the last of them gone there is nothing to narrow.
	ui.effect(function()
		local by = library.by:get()
		if by ~= "all" and not library.has_by(by) then
			library.by:set("all")
		end
	end)
	-- Another part of the library starts at its top, out of any folder.
	local first = true
	ui.effect(function()
		kind:get()
		library.by:get()
		if not first then
			nav.folders:set({})
			offset:set(0)
		end
		first = false
	end)
	-- So does a folder, and out of it one is where one was, once the rows
	-- there are laid out.
	local places: { number } = {}
	local want: number? = nil
	local function come_back()
		local node = view:peek()
		if want and node and node:scroll_info().range > 0 then
			offset:set(want)
			want = nil
		end
	end
	local deep = #nav.folders:peek()
	ui.effect(function()
		local now_ = #nav.folders:get()
		if now_ > deep then
			places[deep + 1] = want or offset:peek()
			want = nil
			offset:set(0)
		elseif now_ < deep then
			want = places[now_ + 1] or 0
			offset:set(want)
		end
		deep = now_
	end)
	-- One that is gone closes.
	ui.effect(function()
		if inside() and its_name() == nil then
			nav.library_back()
		end
	end)
	return ui.column {
		id = "sidebar",
		role = "group",
		label = "Your Library",
		w = edge.reach,
		h_full = true,
		shrink = 0,
		overflow = "hidden",
		rounded = 12,
		bg = "$app.panel",
		border = 1,
		border_over = true,
		border_color = "$border.subtle",
		container = true,
		on_hover = function(on)
			over:set(on)
		end,
		head(over),
		small_plus(),
		kinds(function()
			return Tools { beside = true }
		end),
		library_view.labels(PAD + INSET, PAD + 10),
		ui.div {
			w_full = true,
			h = 1,
			shrink = 0,
			bg = function()
				return if offset:get() > 1 then "$border.subtle" else "transparent"
			end,
		},
		-- The search and the order go up with the rows.
		ui.scroll {
			ref = view,
			id = "library-scroll",
			offset = offset,
			grow = 1,
			basis = 0,
			min_h = 0,
			w_full = true,
			scrollbar = scrollbar(),
			ui.column {
				w_full = true,
				pb = PAD,
				on_resize = come_back,
				tools_over(),
				ui.show(function()
					return #shown:get() == 0 and text:get() ~= ""
				end, function()
					return nothing(function()
						return `Couldn’t find “{text:get()}”`
					end, "Try fewer letters.")
				end),
				library_view.list {
					id = "playlists",
					label = function()
						return about().label
					end,
					items = shown,
					width = edge.width,
					pad = PAD,
					folded = folded,
					tall = function()
						return ui.list {
							id = "playlists",
							label = function()
								return about().label
							end,
							w_full = true,
							px = PAD,
							data = shown,
							key = "id",
							height = ROW,
							virtualize = "ancestor",
							row = function(item: library.Item, _index, row): Node
								return if item.waiting then skeleton(item) elseif item.folder then folder(item, row) else playlist(item, row)
							end,
						}
					end,
				},
				ui.show(function()
					return #library.items(kind:get()) == 0 and text:get() == "" and not library.failed(kind:get())
				end, function()
					return nothing(function()
						return about().none .. " yet"
					end, function()
						return about().hint
					end)
				end),
				ui.show(function()
					return inside() ~= nil and #shown:get() == 0 and text:get() == ""
				end, function()
					return nothing(function()
						return "Nothing in this folder yet"
					end, "Playlists you move here show up here.")
				end),
				ui.show(function()
					return library.failed(kind:get())
				end, function()
					return ui.div {
						w_full = true,
						opacity = words(),
						invisible = compact,
						Note {
							icon = "warning",
							title = function()
								return `{if kind:get() == "all" then "Playlists" else about().label} didn’t load`
							end,
							button = {
								id = "library-again",
								label = "Try again",
								on_click = function()
									library.read(if kind:peek() == "all" then "playlists" else kind:peek())
								end,
							},
							small = true,
						},
					}
				end),
			},
		},
	}
end
