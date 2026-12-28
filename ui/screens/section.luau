-- One section of a page, by its style: cards to look along, side by side or
-- as lines, tiles, or songs. Every kind of page is made of these.

local B = require("../bridge")
local card = require("./card")
local columns = require("./columns")
local list_row = require("./list_row")
local nav = require("./nav")
local selection = require("./selection")
local shelf = require("./shelf")
local show_all = require("./show_all")
local song_row = require("./song_row")
local tile = require("./tile")

local M = {}

local INSET = 24
M.INSET = INSET
-- Cards are made some at a time, as the end of those that are there nears.
local STEP = 30

export type Read = () -> B.Section

-- Something at the end of what is there: once it nears the view, `more` is
-- asked for, and again after each answer for as long as it stays near.
M.End = ui.component(function(props: { id: string?, any: () -> boolean, count: () -> number, more: () -> () }): Node
	local near = ui.use_state(false)
	ui.effect(function()
		local _ = props.count()
		if near:get() and props.any() then
			-- What just came in has to be laid out to push this away.
			ui.after(60, function()
				if near:peek() then
					props.more()
				end
			end)
		end
	end)
	return ui.div {
		id = props.id,
		w_full = true,
		h = 1,
		visible_margin = 500,
		on_visible = function(seen)
			near:set(seen)
		end,
	}
end)

-- How many cards each section had made, for when its page comes back.
local grown: { [string]: number } = {}

local function heading(read: Read): Node
	return ui.show(function()
		return (read().title or "") ~= ""
	end, function()
		return ui.row {
			w_full = true,
			px = INSET,
			mb = 10,
			h = 28,
			gap = 16,
			items = "center",
			shelf.heading(function()
				return read().title or ""
			end),
			ui.show(function()
				return read().more ~= nil
			end, function()
				return show_all(function()
					return read().title or ""
				end, function()
					nav.open(read().more :: string)
				end)
			end),
		}
	end)
end

-- The columns of songs that aren't a playlist's: those their rows fill.
local function look_of(rows: { B.Row }, ranked: boolean): columns.Look
	local look: columns.Look = table.clone(columns.look("found"))
	look.number = ranked
	for _, row in rows do
		look.album = look.album or row.album ~= nil
		look.added = look.added or row.added ~= nil
		look.plays = look.plays or row.plays ~= nil
	end
	if look.added then
		look.plays = false
	end
	return look
end

local function at_once(): number
	return 0
end

local function songs(place: string, read: Read, playable: () -> boolean, ranked: boolean): Node
	local rows = ui.computed(function(): { B.Row }
		return read().rows or {}
	end)
	-- A page that is one list of songs has the keys from the start.
	local selected = selection.use(function()
		return rows:peek()
	end, playable())
	local look = look_of(rows:peek(), ranked)
	local list: song_row.List = {
		look = look,
		play = function(item)
			if playable() then
				B.send("place_play", { uri = item.uri })
			else
				B.send("play_song", { uri = item.uri })
			end
		end,
		is = function(item)
			local p = B.player:get()
			return p ~= nil and p.uri == item.uri
		end,
	}
	return ui.list {
		role = "listbox",
		label = function()
			local title = read().title
			return if title and title ~= "" then title else "Songs"
		end,
		virtualize = "ancestor",
		keyboard = true,
		w_full = true,
		px = 16,
		data = rows,
		key = "id",
		height = look.tall,
		row = function(item: B.Row, _index, row): Node
			return song_row.row(item, row :: any, selected, at_once, list)
		end,
	} :: any
end

local function cards(place: string, read: Read, build: (items: any) -> Node): Node
	local name = `{place}#{read().id}`
	local many = ui.use_state(grown[name] or STEP)
	ui.on_cleanup(function()
		grown[name] = many:peek()
	end)
	local items = ui.computed(function(): { B.Card }
		local all = read().items
		return if #all <= many:get() then all else table.move(all, 1, many:get(), 1, {})
	end)
	return ui.column {
		w_full = true,
		build(items),
		M.End {
			any = function()
				return #read().items > many:get()
			end,
			count = function()
				return many:get()
			end,
			more = function()
				many:set(many:peek() + STEP)
			end,
		},
	}
end

local function lines(items: any): Node
	return ui.div {
		w_full = true,
		px = INSET - 8,
		ui.each(items, function(one: B.Card, _index: any, live: State<any>)
			return list_row.view(one, live)
		end, {
			w_full = true,
			key = function(one: B.Card)
				return one.id
			end,
		}),
	}
end

local function empty(section: B.Section): boolean
	return #section.items == 0 and #(section.rows or {}) == 0
end

export type Props = {
	-- The page it stands on.
	place: string,
	read: Read,
	-- A double click plays the page from there.
	playable: (() -> boolean)?,
	ranked: boolean?,
	-- Asks for what comes after the last one.
	more: (id: string) -> (),
}

M.Section = ui.component(function(props: Props): Node
	local read, place = props.read, props.place
	local first = read()
	local style = first.style
	if style == "shelf" then
		return shelf.Shelf {
			id = `place-{first.id}`,
			place = place,
			title = function()
				return read().title or ""
			end,
			items = ui.computed(function()
				return read().items
			end),
			more = function()
				return read().more
			end,
			rest = function()
				return read().rest == true and not read().loading
			end,
			on_end = function()
				props.more(first.id)
			end,
			inset = INSET,
		}
	end
	return ui.column {
		id = `place-{first.id}`,
		w_full = true,
		heading(read),
		ui.show(function()
			return not empty(read())
		end, function()
			if style == "songs" then
				return songs(place, read, props.playable or function()
					return false
				end, props.ranked == true)
			end
			return cards(place, read, function(items)
				if style == "tiles" then
					return ui.div { w_full = true, px = INSET, tile.grid(items) }
				elseif style == "grid" then
					return ui.div { w_full = true, px = INSET - card.PAD, card.grid(items) }
				end
				return lines(items)
			end)
		end),
		ui.show(function()
			return read().loading == true
		end, function()
			return ui.div { w_full = true, M.bones(style, if empty(read()) then 6 else 2) }
		end),
		M.End {
			any = function()
				local it = read()
				return it.rest == true and not it.loading
			end,
			count = function()
				local it = read()
				return #it.items + #(it.rows or {})
			end,
			more = function()
				props.more(first.id)
			end,
		},
	}
end)

-- Where a section will be, laid out as it.
function M.bones(style: string, count: number?, round: boolean?): Node
	if style == "shelf" then
		return shelf.bones(INSET, round)
	elseif style == "tiles" then
		return ui.div { w_full = true, px = INSET, tile.bones() }
	elseif style == "grid" then
		return ui.div { w_full = true, px = INSET - card.PAD, card.grid_bones(count or 12, round) }
	end
	local out: any = { w_full = true, px = 16 }
	for i = 1, count or 8 do
		out[i] = if style == "songs" then song_row.bones(columns.look("found")) else list_row.bones(round)
	end
	return ui.column(out)
end

return M
