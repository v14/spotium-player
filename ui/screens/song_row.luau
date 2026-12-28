-- One song of a list. It is built once and then follows its row's state,
-- so a skeleton turns into its song in place.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Explicit = require("../ds/explicit")
local Heart = require("./heart")
local IconButton = require("../ds/icon_button")
local TextLink = require("../ds/text_link")
local artists = require("./artists")
local columns = require("./columns")
local drag = require("./drag")
local format = require("../format")
local keeps = require("./keeps")
local many = require("./many")
local menus = require("./menus")
local motion = require("../ds/motion")
local nav = require("./nav")
local now = require("./now")
local right_click = require("../ds/right_click")
local row_look = require("../ds/row_look")
local PlayingBars = require("./playing_bars")
local row_progress = require("./row_progress")
local selection = require("./selection")
local shortcuts = require("./shortcuts")
local skeleton = require("../ds/skeleton")
local songs = require("./songs")

local M = {}

type Live = State<any>

-- The list a row stands in: what plays a row of it, and which row plays.
export type List = {
	look: columns.Look,
	play: (item: B.Row) -> (),
	is: (item: B.Row) -> boolean,
	-- Whether its rows can be taken out, and put in order, asked at the moment.
	edit: (() -> boolean)?,
	order: (() -> boolean)?,
	-- The row after one, and what puts songs before a row.
	after: ((id: string) -> string?)?,
	land: ((song: drag.Song, before: string?) -> ())?,
	-- What takes rows away for good, where that can be done. It asks first.
	remove: ((rows: { B.Row }) -> boolean)?,
	-- The number a row shows, where its position isn't it.
	number: ((item: B.Row) -> number)?,
}

local function can_play(item: B.Row): boolean
	return item.loaded and item.playable ~= false and item.hidden ~= true
end

-- What a key does with the rows it is meant for.
local function act(e: any, list: List, chosen: selection.Selection, meant: () -> { B.Row }): boolean?
	local key: string = e.key
	local edits = list.edit ~= nil and list.edit()
	if e.cmd and not (e.shift or e.alt or e.ctrl) then
		if key == "a" then
			chosen.all()
			return true
		elseif key == "c" or key == "x" then
			local rows = meant()
			if (key == "c" or edits) and many.copy(rows) and key == "x" then
				many.remove(rows)
			end
			return true
		end
		return nil
	elseif e.cmd or e.ctrl or e.alt then
		return nil
	elseif key == "Enter" then
		local rows = meant()
		if #rows > 1 then
			many.play(rows)
		elseif rows[1] and can_play(rows[1]) then
			list.play(rows[1])
		end
		return true
	elseif key == "Backspace" or key == "Delete" then
		if list.remove then
			return list.remove(meant())
		elseif edits then
			many.remove(meant())
		end
		return edits
	elseif e.shift and (key:upper() == "Q" or key:upper() == "N") then
		many.queue(meant(), key:upper() == "N")
		return true
	end
	return nil
end

local function play(list: List, item: B.Row)
	if can_play(item) then
		list.play(item)
	end
end

local function menu(list: List, item: B.Row): { Node }?
	if not item.loaded or not item.uri then
		return nil
	end
	return menus.song {
		uri = item.uri,
		name = item.name,
		liked = if list.look.heart then item.liked == true else nil,
		artist_uri = item.artist_uri,
		by = item.by,
		album_uri = item.album_uri,
		playable = item.playable,
		play = function()
			play(list, item)
		end,
		row = if list.edit and list.edit() then item.id else nil,
		hidden = keeps.hidden(item),
		file = if item.account then item else nil,
	}
end

local function bones(look: columns.Look): Node
	return ui.row {
		w_full = true,
		h = look.tall,
		px = columns.INSET,
		gap = columns.GAP,
		items = "center",
		opacity = skeleton.breath(),
		if look.number then ui.div { w = columns.NUMBER, shrink = 0 } else nil,
		if look.cover then skeleton.bar { w = columns.COVER, h = columns.COVER, rounded = 5 } else nil,
		ui.column {
			grow = columns.TITLE,
			basis = 0,
			gap = 8,
			skeleton.bar { w = "46%", h = 10 },
			if look.artists then skeleton.bar { w = "28%", h = 8 } else nil,
		},
		if look.artist then ui.div { grow = columns.ARTIST, basis = 0, skeleton.bar { w = "48%", h = 8 } } else nil,
		if look.album
			then ui.div { grow = columns.ALBUM, basis = 0, queries = columns.HIDE_ALBUM, skeleton.bar { w = "52%", h = 8 } }
			else nil,
		if look.added
			then ui.div { w = columns.ADDED, shrink = 0, queries = columns.HIDE_ADDED, skeleton.bar { w = 64, h = 8 } }
			else nil,
		if look.plays
			then ui.row { w = columns.PLAYS, shrink = 0, justify = "end", queries = columns.HIDE_PLAYS, skeleton.bar { w = 56, h = 8 } }
			else nil,
		if look.heart then ui.div { w = columns.HEART, shrink = 0 } else nil,
		ui.row { w = columns.LENGTH, shrink = 0, justify = "end", skeleton.bar { w = 28, h = 8 } },
	}
end

-- What plays the row, or pauses it.
local function toggle(list: List, row: Live, size: number, color: any): Node
	local function going(): boolean
		return list.is(row:get()) and now.playing:get()
	end
	return IconButton {
		icon = function()
			return if going() then "pause" else "play"
		end,
		label = function()
			local name = row:get().name or ""
			return if going() then `Pause {name}` else `Play {name}`
		end,
		size = size,
		glyph = 16,
		color = color,
		focusable = false,
		on_click = function()
			if list.is(row:peek()) then
				B.send("toggle")
			else
				play(list, row:peek())
			end
		end,
	}
end

-- Who made it, which leads to them.
local function by_line(row: Live): Node
	return artists.line {
		read = function()
			return row:get()
		end,
		size = 12.5,
	}
end

local function song(list: List, row: Live, over: State<boolean>): Node
	local look = list.look
	local function current(): boolean
		return list.is(row:get())
	end
	local function dimmed(): number
		local item: B.Row = row:get()
		return if item.playable == false or item.hidden then 0.4 else 1
	end
	return ui.row {
		w_full = true,
		h = look.tall,
		px = columns.INSET,
		gap = columns.GAP,
		items = "center",
		if look.number then ui.row {
			w = columns.NUMBER,
			h = look.tall,
			shrink = 0,
			items = "center",
			justify = "center",
			opacity = dimmed,
			ui.switch(function()
				if over:get() and can_play(row:get()) then
					return "button"
				end
				return if current() then "bars" else "number"
			end, {
				number = function()
					return ui.text {
						function()
							local item: B.Row = row:get()
							return tostring(if list.number then list.number(item) else item.position + 1)
						end,
						text_size = "$type.13",
						tabular = true,
						color = "$text.tertiary",
					}
				end,
				bars = function()
					return PlayingBars { size = 14 }
				end,
				button = function()
					return toggle(list, row, 32, "$text.primary")
				end,
			}),
		} else nil,
		if look.cover
			then ui.overlay {
				w = columns.COVER,
				h = columns.COVER,
				shrink = 0,
				Cover {
					src = function()
						return row:get().image
					end,
					size = columns.COVER,
					rounded = 5,
				},
				-- With no number to turn into a button, the cover does.
				if look.number
					then nil
					else ui.show(function()
						return can_play(row:get()) and (over:get() or current())
					end, function()
						return ui.row {
							w_full = true,
							h_full = true,
							items = "center",
							justify = "center",
							rounded = 5,
							bg = "#00000080",
							ui.show(over, function()
								return toggle(list, row, columns.COVER, "#ffffff")
							end, function()
								return PlayingBars { size = 14, color = "#ffffff" }
							end),
						}
					end),
			}
			else nil,
		ui.column {
			grow = columns.TITLE,
			basis = 0,
			min_w = 0,
			gap = 2,
			opacity = dimmed,
			ui.text {
				function()
					return row:get().name or ""
				end,
				literal = true,
				w_full = true,
				min_w = 0,
				truncate = true,
				align = "left",
				text_size = "$type.14",
				weight = 500,
				color = function()
					return if current() then "$accent" else "$text.primary"
				end,
			},
			row_progress(row),
			ui.row {
				w_full = true,
				gap = 6,
				items = "center",
				hidden = if look.artists
					then false
					else function()
						return columns.slim(look) or row:get().explicit ~= true
					end,
				-- An imported file Spotify still works on.
				ui.show(function()
					local item: B.Row = row:get()
					return item.account == true and item.playable == false
				end, function()
					return ui.text { "Processing", shrink = 0, text_size = "$type.12.5", color = "$text.secondary" }
				end),
				ui.show(function()
					return row:get().explicit == true
				end, Explicit),
				if look.artists
					then ui.row {
						grow = 1,
						basis = 0,
						min_w = 0,
						by_line(row),
					}
					else nil,
			},
		},
		if look.artist
			then ui.row {
				grow = columns.ARTIST,
				basis = 0,
				min_w = 0,
				gap = 6,
				items = "center",
				opacity = dimmed,
				ui.show(function()
					return row:get().explicit == true
				end, Explicit),
				ui.row { grow = 1, basis = 0, min_w = 0, by_line(row) },
			}
			else nil,
		if look.album
			then ui.row {
				grow = columns.ALBUM,
				basis = 0,
				min_w = 0,
				opacity = dimmed,
				queries = columns.HIDE_ALBUM,
				hidden = false,
				TextLink {
					read = function()
						return row:get().album or ""
					end,
					go = function()
						local uri = row:get().album_uri
						return if uri
							then function()
								nav.open(uri)
							end
							else nil
					end,
				},
			}
			else nil,
		if look.added
			then ui.row {
				w = columns.ADDED,
				shrink = 0,
				gap = 7,
				items = "center",
				opacity = dimmed,
				queries = columns.HIDE_ADDED,
				hidden = false,
				ui.show(function()
					return row:get().added_by ~= nil
				end, function()
					local by = row:peek().added_by
					return ui.div {
						tooltip = `Added by {by.name}`,
						label = `Added by {by.name}`,
						role = "img",
						Cover {
							src = function()
								return by.image
							end,
							size = 18,
							rounded = 9,
							icon = "person",
						},
					}
				end),
				ui.text {
					function()
						return row:get().added or ""
					end,
					literal = true,
					grow = 1,
					basis = 0,
					min_w = 0,
					truncate = true,
					align = "left",
					text_size = "$type.13",
					color = "$text.tertiary",
				},
			}
			else nil,
		if look.plays
			then ui.text {
				function()
					local plays = row:get().plays
					return if plays then format.count(plays) else ""
				end,
				w = columns.PLAYS,
				shrink = 0,
				align = "end",
				tabular = true,
				truncate = true,
				text_size = "$type.13",
				color = "$text.secondary",
				opacity = dimmed,
				queries = columns.HIDE_PLAYS,
				hidden = false,
			}
			else nil,
		if look.heart then ui.row {
			w = columns.HEART,
			shrink = 0,
			justify = "center",
			ui.show(function()
				return over:get() or row:get().liked == true
			end, function()
				return Heart {
					tooltip = false,
					size = 28,
					glyph = 16,
					focusable = false,
					uri = function()
						return row:get().uri
					end,
					liked = function()
						return row:get().liked == true
					end,
				}
			end),
		} else nil,
		ui.text {
			function()
				return format.clock(row:get().duration_ms or 0)
			end,
			w = columns.LENGTH,
			shrink = 0,
			align = "end",
			tabular = true,
			text_size = "$type.13",
			color = "$text.tertiary",
			opacity = dimmed,
		},
	}
end

-- `turn` says how long a row that was still loading waits before it shows its
-- song. A hundred songs arrive at once; turned in one frame they would hold
-- up the scroll.
function M.row(item: B.Row, row: Live, chosen: selection.Selection, turn: (position: number) -> number, list: List): Node
	local look, tall = list.look, list.look.tall
	local over = ui.use_state(false)
	local ready = ui.use_state(item.loaded)
	local id = item.id
	ui.effect(function()
		local loaded = row:get().loaded
		if loaded and not ready:peek() then
			ui.after(turn(row:peek().position), function()
				ready:set(true)
			end)
		elseif not loaded then
			ready:set(false)
		end
	end)
	local function on(): boolean
		return chosen.has(id)
	end
	local function edits(): boolean
		return list.edit ~= nil and list.edit()
	end
	local function orders(): boolean
		return list.order ~= nil and list.order()
	end
	-- What a key or the menu is meant for: this row, or all the chosen ones
	-- when it is one of them.
	local function meant(): { B.Row }
		local rows = if chosen.has(id) then chosen.rows() else {}
		return if #rows > 1 then rows else { row:peek() }
	end
	local function on_key(e: any): boolean?
		local key = e.key
		if key == "ArrowUp" or key == "ArrowDown" or key == "Home" or key == "End" or key == "PageUp" or key == "PageDown" then
			chosen.moved(e.shift)
			return nil
		elseif key == "Escape" and chosen.count() > 1 then
			chosen.only(id)
			return true
		end
		-- The one-letter keys come before the list's own, which would jump to
		-- the next song that starts with the letter.
		return act(e, list, chosen, meant) or shortcuts.key(e)
	end
	if chosen.key == nil then
		chosen.key = function(e)
			return act(e, list, chosen, chosen.rows)
		end
	end
	local props: any = {
		role = "option",
		label = function()
			local r: B.Row = row:get()
			return if r.loaded then `{r.name}, {r.artists}` else "Loading"
		end,
		selected = on,
		focusable = true,
		w_full = true,
		h = tall,
		variants = row_look { on = on },
		focus = { outline = 0 },
		on_hover = function(inside)
			over:set(inside)
		end,
		on_focus = function()
			chosen.focus(id)
		end,
		on_click = function(e)
			chosen.press(id, { shift = e.shift, cmd = e.cmd })
		end,
		on_double_click = function()
			play(list, row:peek())
		end,
		on_key = on_key,
		context_menu_style = menus.style,
		context_menu = function()
			if right_click.taken() then
				return nil
			end
			if not chosen.has(id) then
				chosen.only(id)
			end
			local rows = meant()
			if #rows > 1 then
				return many.menu(rows, { heart = list.look.heart, edit = edits() })
			end
			return menu(list, row:peek())
		end,
		ui.presence(function()
			return if ready:get() then "song" else "bones"
		end, function(what)
			return if what == "song" then song(list, row, over) else bones(look)
		end, {
			w_full = true,
			h = tall,
			enter = motion.fade_in(220),
			exit = motion.fade(0, 220),
		}),
		drag.line("page", id),
		on_drag = function()
			local r: B.Row = row:peek()
			if not r.loaded or not r.uri then
				return nil
			end
			local song: drag.Song = { uri = r.uri, name = r.name or "", row = if orders() then id else nil }
			local rows = meant()
			if #rows > 1 then
				song.songs = songs.of(rows)
				song.rows = songs.ids(rows)
			end
			return song :: any
		end,
		drag_preview = drag.preview,
		drag_preview_anchor = { 0, 0 },
		drag_preview_offset = { 12, 10 },
		on_drag_end = drag.over,
	}
	if list.order and list.land and list.after then
		drag.target(props, "page", id, function(what)
			-- A playlist can be carried too, which has no place here.
			return orders() and not (what :: any).side
		end, list.after, list.land)
	end
	return ui.overlay(props)
end

M.bones = bones

return M
