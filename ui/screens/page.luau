-- An open page: its header, what one does with it, its chips and its songs,
-- all in one scroll view. What depends on the scroll position (the slim
-- bar, the picture's drift) follows it by `ui.map`, so scrolling runs no
-- script but the building of rows that come into view.

local B = require("../bridge")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Note = require("../ds/note")
local chips = require("./chips")
local columns = require("./columns")
local dj = require("./dj")
local drag = require("./drag")
local head = require("./head")
local local_files = require("./local_files")
local header = require("./header")
local many = require("./many")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local page_end = require("./page_end")
local scrollbar = require("../ds/scrollbar")
local selection = require("./selection")
local shelf = require("./shelf")
local song_row = require("./song_row")
local suggested = require("./suggested")
local toolbar = require("./toolbar")

local BAR = 56
local LABELS = 34
-- Room under the last song.
local FOOT = 24
-- A disc's heading, over its first song.
local DISC = 46
-- An artist's popular songs: the heading, and how many show at first.
local POPULAR, FEW = 48, 5
-- The slim bar starts to come this far from the header's foot, as the play
-- button goes under it, and is there after as much again as `COMES`.
local SLIM, COMES = 10 - BAR, 48

local function label(props: { text: string, by: B.SortBy, w: number?, grow: number?, align: string?, icon: string?, queries: any?, read: () -> B.Page }): Node
	local read = props.read
	local function here(): boolean
		return read().sort == props.by
	end
	local function press()
		-- One way, the other, then back to the page's own order.
		local page = read()
		local first = props.by == "added" or props.by == "date"
		if page.sort ~= props.by then
			B.send("sort", { by = props.by, descending = first })
		elseif page.descending == first then
			B.send("sort", { by = props.by, descending = not first })
		else
			B.send("sort", { by = "custom", descending = false })
		end
	end
	return ui.row {
		id = `sort-{props.by}`,
		role = "button",
		label = `Sort by {props.text:lower()}`,
		focusable = true,
		focus_on_press = false,
		w = props.w,
		grow = props.grow,
		basis = if props.grow then 0 else nil,
		shrink = if props.w then 0 else nil,
		min_w = 0,
		h = LABELS,
		gap = 5,
		items = "center",
		justify = if props.align == "end" then "end" else "start",
		queries = props.queries,
		color = function()
			return if here() then "$text.primary" else "$text.tertiary"
		end,
		hover = { color = "$text.primary" },
		on_click = press,
		on_key = function(e)
			if e.key == "Enter" then
				press()
				return true
			end
			return nil
		end,
		if props.icon then Icon { props.icon, size = 16 } else ui.text { props.text, text_size = "$type.12", weight = 500 },
		ui.show(here, function()
			return ui.row {
				rotate = ui.tween(
					ui.computed(function()
						return not read().descending
					end),
					{ from = 0, to = 180, duration = motion.ms(motion.BASE), ease = motion.OUT }
				),
				Icon { "arrow", size = 11 },
			}
		end),
	}
end

-- A label that only names its column.
local function plain(text: string, icon: string?): Node
	if icon then
		return ui.div { role = "img", label = text, color = "$text.tertiary", Icon { icon, size = 16 } }
	end
	return ui.text { text, text_size = "$type.12", weight = 500, color = "$text.tertiary" }
end

local function labels(read: () -> B.Page, up: State<boolean>, look: columns.Look, kind: string): Node
	-- An album keeps its own order.
	local function name(text: string, by: B.SortBy, align: string?, icon: string?): Node
		return if kind == "album"
			then plain(text, icon)
			else label { text = text, by = by, read = read, align = align, icon = icon }
	end
	return ui.overlay {
		id = "labels",
		w_full = true,
		h = LABELS,
		sticky_top = BAR,
		invisible = B.bare,
		z = 2,
		-- The slim bar's ground, once the labels have come up to it.
		ui.div {
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			bottom = 0,
			bg = "$app.bar",
			backdrop_blur = 28,
			opacity = ui.tween(up, { from = 0, to = 1, duration = motion.FAST }),
		},
		ui.div { id = "labels-rule", absolute = true, left = 24, right = 24, bottom = 0, h = 1, bg = "$border" },
		ui.row {
			w_full = true,
			h = LABELS,
			px = 16 + columns.INSET,
			gap = columns.GAP,
			items = "center",
			if look.number
				then ui.text { "#", w = columns.NUMBER, shrink = 0, align = "center", text_size = "$type.12", color = "$text.tertiary" }
				else nil,
			ui.row {
				grow = columns.TITLE,
				basis = if look.cover then columns.COVER + columns.GAP else 0,
				min_w = 0,
				name("Title", "title"),
			},
			if look.artist
				then ui.row { grow = columns.ARTIST, basis = 0, min_w = 0, name("Artist", "artist") }
				else nil,
			if look.album
				then ui.row {
					grow = columns.ALBUM,
					basis = 0,
					min_w = 0,
					queries = columns.HIDE_ALBUM,
					name("Album", "album"),
				}
				else nil,
			if look.added
				then ui.row {
					w = columns.ADDED,
					shrink = 0,
					queries = columns.HIDE_ADDED,
					if kind == "show" then name("Date", "date") else name("Date added", "added"),
				}
				else nil,
			if look.plays
				then ui.row { w = columns.PLAYS, shrink = 0, justify = "end", queries = columns.HIDE_PLAYS, plain("Plays") }
				else nil,
			if look.heart then ui.div { w = columns.HEART, shrink = 0 } else nil,
			ui.row { w = columns.LENGTH, shrink = 0, justify = "end", name("Length", "duration", "end", "clock") },
		},
	}
end

-- The bar the header gives way to.
local function slim(read: () -> B.Page, offset: State<number>, on: State<boolean>): Node
	-- The places move with the header's height.
	local function at(more: number): () -> number
		return function()
			return head.height:get() + SLIM + more
		end
	end
	local shown = ui.map(offset, { from = { at(0), at(COMES) }, to = { 0, 1 }, clamp = true })
	return ui.overlay {
		id = "slim-bar",
		absolute = true,
		left = 0,
		right = 0,
		top = 0,
		h = BAR,
		pointer_events = function()
			return if on:get() then "auto" else "none"
		end,
		invisible = function()
			return not on:get()
		end,
		opacity = shown,
		ui.div { absolute = true, top = 0, left = 0, right = 0, bottom = 0, bg = "$app.bar", backdrop_blur = 28 },
		ui.row {
			w_full = true,
			h = BAR,
			px = 24,
			gap = 12,
			items = "center",
			y = if motion.reduced_now() then 0 else ui.map(offset, { from = { at(0), at(COMES + 20) }, to = { 12, 0 }, clamp = true }),
			header.play_button(34, "play-slim"),
			ui.text {
				function()
					return read().title
				end,
				literal = true,
				grow = 1,
				basis = 0,
				truncate = true,
				align = "left",
				text_size = "$type.16",
				weight = 650,
			},
			if read().kind ~= "artist" and not read().is_dj
				then IconButton {
					icon = "search",
					label = "Search in this page",
					size = 32,
					glyph = 17,
					focusable = false,
					on_click = nav.find,
				}
				else nil,
		},
	}
end

-- What an artist has beside the popular songs: records by kind, and others
-- like them. It comes a moment after the page.
local function more_of(read: () -> B.Page): Node
	local uri = read().uri
	local function artist(): B.Artist?
		local now = B.artist:get()
		return if now and now.uri == uri then now else nil
	end
	local last: B.Artist? = nil
	local shelves = ui.computed(function(): { B.Shelf }
		-- While another page takes its place, it keeps showing its own.
		last = artist() or last
		if last == nil then
			return {}
		end
		local out = table.clone(last.releases)
		if #last.related > 0 then
			table.insert(out, { id = "related", title = "Fans also like", items = last.related })
		end
		return out
	end)
	return ui.column {
		w_full = true,
		pt = 26,
		gap = 14,
		ui.show(function()
			return artist() ~= nil or #shelves:get() > 0
		end, function()
			return ui.each(shelves, function(one: B.Shelf, _index: any, live: State<any>)
				return shelf.Shelf {
					id = `shelf-{one.id}`,
					place = uri,
					title = function()
						return live:get().title
					end,
					items = ui.computed(function()
						return live:get().items
					end),
					inset = 24,
				}
			end, {
				w_full = true,
				gap = 14,
				key = function(one: B.Shelf)
					return one.id
				end,
			})
		end, function()
			return ui.column { w_full = true, gap = 14, shelf.bones(24), shelf.bones(24, true) }
		end),
	}
end

-- How far each page was scrolled, for when one comes back to it.
local places: { [string]: number } = {}

return ui.component(function(): Node
	local read = header.reader()
	local uri, kind = read().uri, read().kind
	local look = columns.look(kind)
	local popular = kind == "artist"
	local files = kind == "local"
	-- How high what stands over the songs of Local Files is.
	local over_songs = ui.use_state(0)
	-- DJ has no list of songs, and nothing to search in.
	local is_dj = read().is_dj == true
	local HEIGHT = look.tall
	local offset = ui.use_state(if nav.returning() then places[uri] or 0 else 0)
	-- The place to come back to, while the page is still too short for it.
	local want: number? = if offset:peek() > 0 then offset:peek() else nil
	ui.on_cleanup(function()
		places[uri] = want or offset:peek()
	end)
	-- What stays over the songs once they scroll.
	local over = if popular or is_dj then BAR else BAR + LABELS
	local slim_on = ui.use_state(false)
	local labels_up = ui.use_state(false)
	local with_chips = chips.open(read)
	local field = ui.ref()
	local view = ui.ref()

	local function come_back()
		local node = view:peek()
		local info = if want and node then node:scroll_info() else nil
		if not want or not info then
			return
		end
		if info.range >= want then
			offset:set(want)
			want = nil
		elseif offset:peek() < info.range then
			offset:set(info.range)
		end
	end

	-- Where the songs begin.
	local function top(): number
		return head.height:peek() + toolbar.HEIGHT + (if popular then POPULAR else LABELS) + (if with_chips:peek() then chips.HEIGHT else 0) + over_songs:peek()
	end

	-- Say which rows are on screen, at most every 80 ms: when rows are
	-- built, when the scroll comes to rest, and when the rows change.
	local said_first, said_last = -1, -1
	local function say()
		local total = B.rows:len()
		if total == 0 then
			return
		end
		local from = offset:peek() - (top() - over)
		local height = view.height or 700
		local first = math.clamp(math.floor(from / HEIGHT), 0, total - 1)
		local last = math.clamp(math.ceil((offset:peek() + height - top()) / HEIGHT), first, total - 1)
		if first ~= said_first or last ~= said_last then
			said_first, said_last = first, last
			B.send("rows_shown", { first = first, last = last })
		end
	end
	-- The page owns the wait. A timer started by a row would go with the
	-- row when it scrolls away, and nothing would be said.
	local due = ui.use_state(false)
	ui.effect(function()
		if due:get() then
			ui.after(80, function()
				due:set(false)
				say()
			end)
		end
	end)
	local function soon()
		due:set(true)
	end
	-- Rows turn into songs from the top of the view down, then those
	-- beyond its edges.
	local function turn(position: number): number
		local place = position - math.max(0, (offset:peek() - top() + over) // HEIGHT)
		return if place >= 0 and place < 16 then place * 14 else 230 + math.abs(place) % 16 * 16
	end
	local rested = ui.debounced(offset, 80, { every = true })
	ui.effect(function()
		rested:get()
		soon()
	end)
	-- A new order or filter puts other songs in the same places.
	local order = ui.computed(function()
		local page = read()
		return `{page.filter}\0{page.sort}\0{tostring(page.descending)}\0{page.total}\0{tostring(page.loading)}`
	end)
	ui.effect(function()
		order:get()
		said_first = -1
		soon()
	end)

	ui.on_cleanup(nav.on_find(function()
		if is_dj then
			nav.search()
			return
		end
		local from = offset:peek()
		if from > head.height:peek() - BAR - 20 then
			-- A short way glides; a long one would only blur past.
			if from < 4000 and not motion.reduced_now() then
				anime.animate(offset, { value = 0, duration = 260, ease = motion.OUT })
			else
				offset:set(0)
			end
		end
		local input = field:get()
		if input then
			input:focus()
		end
	end))

	-- An album's discs: its heading goes over a disc's first song, which
	-- starts its numbers again.
	local discs = ui.computed(function(): { numbers: { [string]: number }, first: { [string]: number }, heights: { number }, any: boolean }
		local numbers, first, heights, any = {}, {}, {}, false
		if kind == "album" then
			local rows: { B.Row } = B.rows:get()
			local plain_order = read().sort == "custom" and read().filter == ""
			local disc, start = nil :: number?, 0
			for i, item in rows do
				heights[i] = HEIGHT
				if item.disc and item.disc ~= disc then
					disc, start = item.disc, i - 1
					if plain_order then
						first[item.id] = item.disc
						heights[i] = HEIGHT + DISC
						any = any or item.disc > 1
					end
				end
				numbers[item.id] = if item.disc and plain_order then i - start else item.position + 1
			end
			if not any then
				table.clear(first)
				for i in heights do
					heights[i] = HEIGHT
				end
			end
		end
		return { numbers = numbers, first = first, heights = heights, any = any }
	end)

	local list: song_row.List = {
		look = look,
		play = function(item)
			B.send("play_row", { id = item.id })
		end,
		is = now.is_row,
		edit = if kind == "playlist"
			then function()
				return read().can_edit == true
			end
			else nil,
		order = if kind == "playlist"
			then function()
				local page, chip = read(), B.chips:peek()
				return page.can_edit == true and page.sort == "custom" and page.filter == "" and (chip == nil or chip.selected == nil)
			end
			else nil,
		after = function(id)
			local rows = B.rows:peek()
			for i, item in rows do
				if item.id == id then
					return if rows[i + 1] then rows[i + 1].id else nil
				end
			end
			return nil
		end,
		land = many.land,
		remove = if files then local_files.remove else nil,
		number = if kind == "album"
			then function(item: B.Row): number
				return discs:get().numbers[item.id] or item.position + 1
			end
			else nil,
	}

	-- An artist's popular songs are a few until one asks for the rest.
	local all = ui.use_state(false)
	local shown: any = if popular
		then ui.computed(function(): { B.Row }
			local rows = B.rows:get()
			return if all:get() or #rows <= FEW then rows else table.move(rows, 1, FEW, 1, {})
		end)
		else B.rows
	drag.scrolls("page", view, offset, over)
	local selected = selection.use(function()
		return shown:peek()
	end, true)

	local state = ui.computed(function(): string
		local page = read()
		if is_dj then
			return "dj"
		elseif page.error then
			return "error"
		elseif page.loading then
			return "loading"
		elseif page.total > 0 then
			return "songs"
		end
		return if page.filter ~= "" then "no-match" else "empty"
	end)

	return ui.overlay {
		w_full = true,
		h_full = true,
		ui.scroll {
			id = "page",
			ref = view,
			w_full = true,
			h_full = true,
			offset = offset,
			scrollbar = scrollbar(8),
			scroll_padding = { top = over + 6, bottom = FOOT } :: any,
			on_wheel = function()
				want = nil
				return nil
			end,
			ui.column {
				w_full = true,
				pb = FOOT,
				on_resize = come_back,
				-- Out of sight, the slim bar takes over.
				ui.div {
					absolute = true,
					left = 0,
					top = function()
						return head.height:get() + SLIM
					end,
					w = 1,
					h = 1,
					on_visible = function(visible)
						slim_on:set(not visible)
					end,
				},
				header.view { offset = offset },
				toolbar.view(read, field),
				chips.view(with_chips),
				if files then local_files.over_songs(over_songs) else nil,
				-- Out of sight, the labels have come up to the slim bar.
				ui.div {
					w_full = true,
					h = 0,
					ui.div {
						absolute = true,
						left = 0,
						top = -BAR,
						w = 1,
						h = 1,
						on_visible = function(visible)
							labels_up:set(not visible)
						end,
					},
				},
				if popular
					then ui.row { w_full = true, h = POPULAR, px = 24, items = "center", shelf.heading("Popular") }
					elseif is_dj then nil
					else labels(read, labels_up, look, kind),
				ui.switch(state, {
					dj = dj.body,
					songs = function()
						local songs: any = {
							id = "songs",
							role = "listbox",
							label = if kind == "show" then "Episodes" else "Songs",
							virtualize = "ancestor",
							keyboard = true,
							w_full = true,
							px = 16,
							data = shown,
							key = "id",
							row = function(item: B.Row, _index, row): Node
								if not item.loaded then
									soon()
								end
								local line = song_row.row(item, row :: any, selected, turn, list)
								local disc = if kind == "album" then discs:peek().first[item.id] else nil
								if disc == nil then
									return line
								end
								return ui.column {
									w_full = true,
									ui.row {
										w_full = true,
										h = DISC,
										px = columns.INSET + 11,
										gap = 10,
										items = "center",
										color = "$text.secondary",
										Icon { "disc", size = 17 },
										ui.text { `Disc {disc}`, heading = 3, text_size = "$type.14", weight = 600 },
									},
									line,
								}
							end,
						}
						if kind == "album" then
							songs.heights = function()
								return discs:get().heights
							end
						else
							songs.height = HEIGHT
						end
						return ui.list(songs)
					end,
					loading = function()
						local bones: any = { w_full = true, px = 16, label = "Loading", role = "status" }
						for i = 1, if popular then FEW else 10 do
							bones[i] = song_row.bones(look)
						end
						return ui.column(bones)
					end,
					empty = function()
						local page = read()
						if popular then
							return Note { icon = "note", title = "No popular songs yet" }
						elseif files then
							return local_files.empty()
						elseif kind == "liked" then
							return Note { icon = "heart", title = "No songs here yet", text = "Songs you add to Liked Songs show up here." }
						elseif kind == "show" then
							return Note { icon = "podcast", title = "No episodes yet" }
						elseif kind == "album" then
							return Note { icon = "disc", title = "No songs here" }
						end
						return Note {
							icon = "note",
							title = "No songs here yet",
							text = "Songs added to this playlist show up here.",
							button = if page.can_edit then { id = "find-songs", label = "Find songs", on_click = nav.search } else nil,
						}
					end,
					["no-match"] = function()
						return ui.presence(function()
							return read().filter
						end, function(filter)
							return Note {
								icon = "search",
								title = if kind == "show" then `No episodes match “{filter}”` else `No songs match “{filter}”`,
								text = "Check the spelling, or try fewer letters.",
							}
						end, { w_full = true })
					end,
					error = function()
						return Note {
							icon = "warning",
							title = "This page did not load",
							text = read().error,
							button = {
								id = "retry",
								label = "Try again",
								on_click = function()
									B.send("retry_page")
								end,
							},
						}
					end,
				}),
				if kind == "playlist"
					then suggested {
						read = read,
						ready = function()
							return state:get() == "songs" or state:get() == "empty"
						end,
					}
					else nil,
				if popular
					then ui.show(function()
						return state:get() == "songs" and B.rows:len() > FEW
					end, function()
						return ui.row {
							px = 16,
							pt = 8,
							ui.row {
								id = "see-more",
								role = "button",
								focusable = true,
								focus_on_press = false,
								h = 32,
								px = 12,
								items = "center",
								rounded = 8,
								color = "$text.secondary",
								hover = { color = "$text.primary", bg = "$hover" },
								on_click = ui.toggle(all),
								ui.text {
									function()
										return if all:get() then "Show less" else "See more"
									end,
									text_size = "$type.13",
									weight = 600,
								},
							},
						}
					end)
					else nil,
				if popular
					then ui.show(function()
						return state:get() ~= "error"
					end, function()
						return more_of(read)
					end)
					else nil,
				page_end(read, function()
					return state:get() == "songs"
				end),
			},
		},
		slim(read, offset, slim_on),
	}
end)
