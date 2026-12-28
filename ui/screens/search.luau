-- What the search finds: the best answer beside the first songs, then the
-- rest by kind. A pill shows one kind alone.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local Note = require("../ds/note")
local card = require("./card")
local chip_row = require("./chip_row")
local columns = require("./columns")
local entries = require("./entries")
local list_row = require("./list_row")
local menus = require("./menus")
local motion = require("../ds/motion")
local nav = require("./nav")
local open = require("./open")
local pill = require("./pill")
local press = require("./press")
local scrollbar = require("../ds/scrollbar")
local section = require("./section")
local selection = require("./selection")
local shelf = require("./shelf")
local show_all = require("./show_all")
local skeleton = require("../ds/skeleton")
local song_row = require("./song_row")
local top_bar = require("./top_bar")

local INSET, PILLS, FIRST = 24, 60, 4
-- The top result stands as tall as the songs beside it.
local TOP = FIRST * columns.look("found").tall

type Kind = "all" | "songs" | "artists" | "albums" | "playlists" | "shows" | "episodes"
local KINDS: { { kind: Kind, label: string } } = {
	{ kind = "all", label = "All" },
	{ kind = "songs", label = "Songs" },
	{ kind = "artists", label = "Artists" },
	{ kind = "albums", label = "Albums" },
	{ kind = "playlists", label = "Playlists" },
	{ kind = "shows", label = "Podcasts" },
	{ kind = "episodes", label = "Episodes" },
}

local picked = ui.state("search-kind", "all" :: Kind)
local place = 0

local function found(kind: Kind): { any }
	local s: any = B.search:get()
	return if s then s[kind] or {} else {}
end

local list: song_row.List = {
	look = columns.look("found"),
	play = function(item)
		B.send("play_song", { uri = item.uri })
	end,
	is = function(item)
		local p = B.player:get()
		return p ~= nil and p.uri == item.uri
	end,
}

local function browse()
	nav.open(entries.BROWSE.uri)
end

local function at_once(): number
	return 0
end

-- The best answer, large.
local function top_result(): Node
	return ui.presence(function(): string?
		local s = B.search:get()
		return if s and s.top then s.top.uri else nil
	end, function()
		local first = (B.search:peek() :: B.Search).top :: B.Card
		local over = ui.use_state(false)
		local art = ui.ref()
		local function read(): B.Card
			local s = B.search:get()
			if s and s.top and s.top.uri == first.uri then
				first = s.top
			end
			return first
		end
		local function go()
			open.card(first, art:peek())
		end
		return ui.overlay {
			id = "top-result",
			role = "button",
			label = `{first.title}, {first.subtitle or ""}`,
			focusable = true,
			focus_on_press = false,
			w_full = true,
			h = TOP,
			rounded = 10,
			bg = "$app.quiet",
			hover = { bg = "$app.quiet.hover" },
			on_hover = function(inside)
				over:set(inside)
			end,
			on_click = go,
			on_key = press(go),
			context_menu_style = menus.style,
			context_menu = function()
				return menus.card(read())
			end,
			ui.column {
				w_full = true,
				h_full = true,
				p = 20,
				gap = 4,
				ui.div {
					ref = art,
					shrink = 0,
					Cover {
						src = function()
							return read().image
						end,
						size = 104,
						rounded = if first.round then 52 else 8,
						icon = if first.kind == "artist" then "person" else "note",
						own = first.kind,
						shadow = "$shadow.md",
					},
				},
				ui.div { grow = 1 },
				ui.text {
					first.title,
					literal = true,
					w_full = true,
					truncate = true,
					align = "left",
					text_size = "$type.28",
					line_height = "$line.36",
					weight = 700,
					letter_spacing = -0.5,
				},
				ui.text {
					function()
						return read().subtitle or ""
					end,
					literal = true,
					w_full = true,
					truncate = true,
					align = "left",
					text_size = "$type.13",
					color = "$text.secondary",
				},
			},
			ui.div {
				absolute = true,
				right = 18,
				bottom = 18,
				card.play_button(function()
					local it = read()
					return { uri = it.uri, kind = it.kind, name = it.title }
				end, over, 50),
			},
		}
	end, { w_full = true, enter = motion.fade_in(motion.FAST) })
end

local function songs(read: () -> { B.Row }): Node
	local rows = ui.computed(read)
	local selected = selection.use(function()
		return rows:peek()
	end)
	return ui.each(rows, function(item: B.Row, _index: any, live: State<any>)
		return song_row.row(item, live, selected, at_once, list)
	end, {
		w_full = true,
		key = function(item: B.Row)
			return item.id
		end,
	})
end

local function everything(): Node
	local parts: any = { w_full = true, gap = 24 }
	table.insert(
		parts,
		ui.row {
			w_full = true,
			px = INSET,
			gap = 20,
			queries = { { max_width = 720, style = { direction = "column" } } },
			ui.show(function()
				local s = B.search:get()
				return s ~= nil and s.top ~= nil
			end, function()
				return ui.column {
					grow = 2,
					basis = 0,
					min_w = 0,
					gap = 10,
					queries = { { max_width = 720, style = { grow = 0, basis = "auto", w_full = true } } },
					shelf.heading_row("Top result"),
					top_result(),
				}
			end),
			ui.show(function()
				return #found("songs") > 0
			end, function()
				return ui.column {
					grow = 3,
					basis = 0,
					min_w = 0,
					gap = 10,
					queries = { { max_width = 720, style = { grow = 0, basis = "auto", w_full = true } } },
					ui.row {
						w_full = true,
						h = 28,
						gap = 16,
						items = "center",
						shelf.heading("Songs"),
						ui.show(function()
							return #found("songs") > FIRST
						end, function()
							return show_all(function()
								return "Songs"
							end, function()
								picked:set("songs")
							end)
						end),
					},
					ui.div {
						w_full = true,
						songs(function()
							local all = found("songs")
							return table.move(all, 1, math.min(#all, FIRST), 1, {})
						end),
					},
				}
			end),
		}
	)
	for _, one in KINDS do
		if one.kind ~= "all" and one.kind ~= "songs" then
			local items = ui.computed(function(): { B.Card }
				return found(one.kind)
			end)
			table.insert(
				parts,
				ui.show(function()
					return #items:get() > 0
				end, function()
					return shelf.Shelf {
						id = `found-{one.kind}`,
						title = function()
							return one.label
						end,
						items = items,
						show = function()
							picked:set(one.kind)
						end,
						inset = INSET,
					}
				end)
			)
		end
	end
	return ui.column(parts)
end

-- One kind alone, all of it there is.
local function alone(kind: Kind): Node
	return section.Section {
		place = B.SEARCH,
		read = function(): B.Section
			local s: any = B.search:get()
			local all = found(kind)
			return {
				id = kind,
				style = if kind == "songs" then "songs" else "grid",
				items = if kind == "songs" then {} else all,
				rows = if kind == "songs" then all else nil,
				rest = s ~= nil and s.rest ~= nil and s.rest[kind] == true,
				loading = s ~= nil and s.more == kind,
			}
		end,
		more = function()
			B.send("search_more", { kind = kind })
		end,
	}
end

-- What was opened from a search before, while there are no words.
local function recent(): Node
	return ui.column {
		id = "searches",
		w_full = true,
		px = INSET - 8,
		ui.row {
			w_full = true,
			h = 28,
			px = 8,
			mb = 10,
			gap = 16,
			items = "center",
			shelf.heading("Recent searches"),
			show_all(function()
				return "Recent searches"
			end, function()
				B.send("searches_clear", {})
			end, "Clear", "searches-clear"),
		},
		ui.each(ui.computed(function(): { B.Card }
			return B.searches:get() or {}
		end), function(one: B.Card, _index: any, live: State<any>)
			return list_row.view(one, live, function()
				B.send("search_forget", { uri = one.uri })
			end)
		end, {
			w_full = true,
			key = function(one: B.Card)
				return one.id
			end,
		}),
		ui.row {
			px = 8,
			pt = 18,
			Button { id = "browse", label = "Browse all", icon = Icon { "compass", size = 17 }, on_click = browse },
		},
	}
end

local function bones(): Node
	-- Where a title will be.
	local function title(): Node
		return ui.row { h = 38, pb = 10, items = "center", opacity = skeleton.breath(), skeleton.bar { w = 96, h = 14 } }
	end
	local rows: any = { grow = 3, basis = 0, min_w = 0, title() }
	for i = 1, FIRST do
		rows[i + 1] = song_row.bones(columns.look("found"))
	end
	return ui.column {
		w_full = true,
		gap = 24,
		role = "status",
		label = "Searching",
		ui.row {
			w_full = true,
			px = INSET,
			gap = 20,
			ui.column {
				grow = 2,
				basis = 0,
				title(),
				ui.div { w_full = true, h = TOP, rounded = 10, bg = "$app.well", opacity = skeleton.breath() },
			},
			ui.column(rows),
		},
		shelf.bones(INSET),
	}
end

return ui.component(function(): Node
	local offset = ui.use_state(if nav.returning() then place else 0)
	ui.on_cleanup(function()
		place = offset:peek()
	end)
	local function words(): string
		return (top_bar.text:get():match("^%s*(.-)%s*$") :: any) :: string
	end
	-- New words are read from their top, with every kind of answer.
	local before = words()
	ui.effect(function()
		local text = words()
		if text ~= before then
			before = text
			offset:set(0)
			if text == "" then
				picked:set("all")
			end
		end
	end)
	local kind = picked:peek()
	ui.effect(function()
		if picked:get() ~= kind then
			kind = picked:get()
			offset:set(0)
		end
	end)
	local any = ui.computed(function(): boolean
		for _, one in KINDS do
			if one.kind ~= "all" and #found(one.kind) > 0 then
				return true
			end
		end
		return false
	end)
	local state = ui.computed(function(): string
		local s = B.search:get()
		if words() == "" then
			return "blank"
		elseif any:get() then
			-- What was found last stays until there is something newer.
			return if picked:get() == "all" then "all" elseif picked:get() == "songs" then "songs" else "cards"
		elseif s and s.error then
			return "error"
		elseif s and not s.loading and s.text:match("^%s*(.-)%s*$") == words() then
			return "none"
		end
		return "loading"
	end)
	local pills: any = { gap = 8, h = PILLS, items = "center" }
	for i, one in KINDS do
		pills[i] = pill.view {
			id = `found-pill-{one.kind}`,
			label = one.label,
			hidden = function()
				return one.kind ~= "all" and #found(one.kind) == 0 and picked:get() ~= one.kind
			end,
			on = function()
				return picked:get() == one.kind
			end,
			press = function()
				picked:set(one.kind)
			end,
		}
	end
	return ui.column {
		w_full = true,
		h_full = true,
		ui.show(any, function()
			return chip_row { name = "found-pills", role = "tablist", label = "Show", h = PILLS, px = INSET, wheel = true, chips = ui.row(pills) }
		end),
		ui.scroll {
			id = "search-page",
			w_full = true,
			grow = 1,
			basis = 0,
			min_h = 0,
			offset = offset,
			scrollbar = scrollbar(8),
			ui.column {
				w_full = true,
				pt = function()
					return if any:get() then 4 else PILLS + 4
				end,
				pb = 24,
				ui.switch(state, {
					all = everything,
					songs = function()
						return alone("songs")
					end,
					cards = function()
						return ui.presence(picked, function(kind)
							return alone(kind :: Kind)
						end, { w_full = true })
					end,
					loading = bones,
					blank = function()
						return ui.show(function()
							local before = B.searches:get()
							return before ~= nil and #before > 0
						end, recent, function()
							return Note {
								icon = "search",
								title = "Search Spotify",
								text = "Songs, artists, albums, playlists and podcasts. A link you paste opens.",
								button = { id = "browse", label = "Browse all", on_click = browse },
							}
						end)
					end,
					none = function()
						return Note {
							icon = "search",
							title = function()
								return `Nothing found for “{words()}”`
							end,
							text = "Check the spelling, or try fewer words.",
						}
					end,
					error = function()
						return Note {
							icon = "warning",
							title = "The search did not work",
							text = function()
								local s = B.search:get()
								return if s and s.error then s.error else ""
							end,
							button = {
								id = "retry-search",
								label = "Try again",
								on_click = function()
									B.send("search", { text = top_bar.text:peek() })
								end,
							},
						}
					end,
				}),
			},
		},
	}
end)
