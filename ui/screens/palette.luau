-- ⌘K: whatever the listener has, and what the app can do, found by a few
-- letters. It looks through the library that is already here, so it answers
-- as fast as one types.

local B = require("../bridge")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local finder = require("./finder")
local library = require("./library")
local nav = require("./nav")
local now = require("./now")
local shortcuts = require("./shortcuts")
local top_bar = require("./top_bar")

local M = {}

local MOST = 40
local TOP = 96
local SAYS: { [string]: string } = { playlist = "Playlist", album = "Album", artist = "Artist", show = "Podcast", liked = "Playlist", ["local"] = "Playlist", song = "Song", episode = "Episode" }
local FALLBACK: { [string]: string } = { album = "disc", artist = "person", show = "podcast", episode = "podcast" }

type Entry = {
	id: string,
	name: string,
	low: string,
	line: string?,
	image: string?,
	round: boolean?,
	icon: string?,
	says: string,
	keys: { string }?,
	-- How much it counts among equals: when it was played, newest first.
	played: number,
	uri: string?,
	kind: string?,
	run: (() -> ())?,
}

local function entry(id: string, name: string, says: string): Entry
	return { id = id, name = name, low = name:lower(), says = says, played = 0 }
end

-- Everything that can be found: the library, what was played lately, and
-- the commands that can be done now.
local function gather(): ({ Entry }, { Entry })
	local all: { Entry }, recent: { Entry } = {}, {}
	local there: { [string]: Entry } = {}
	local function add(uri: string, name: string, kind: string, image: string?, line: string?, round: boolean?, played: number?): Entry
		local had = there[uri]
		if had then
			had.played = math.max(had.played, played or 0)
			return had
		end
		local says = SAYS[kind] or ""
		local one = entry(uri, name, says)
		-- “Album · Somebody” would say twice what the row says at its end.
		if line and says ~= "" and line:sub(1, #says) == says then
			line = line:sub(#says + 1):match("^ · (.+)$")
		end
		one.uri, one.kind, one.image, one.line, one.round = uri, kind, image, line, round
		one.icon, one.played = FALLBACK[kind], played or 0
		there[uri] = one
		table.insert(all, one)
		return one
	end
	add(B.LIKED, library.LIKED.name, "liked")
	if library.has_files() then
		add(B.LOCAL, library.LOCAL.name, "local")
	end
	for _, kind in { "playlists", "albums", "artists", "shows" } :: { library.Kind } do
		local is = kind:sub(1, -2)
		for _, item in library.items(kind) do
			if not item.waiting and not item.folder and item.uri ~= B.LIKED then
				add(item.uri, item.name, is, item.image, item.owner, item.round, item.played)
			end
		end
	end
	local home: B.Home? = B.home:get()
	for _, card in if home then home.recent else {} do
		table.insert(recent, add(card.uri, card.title, card.kind, card.image, card.subtitle, card.round, card.played))
	end
	if #recent == 0 then
		for _, one in all do
			if one.played > 0 then
				table.insert(recent, one)
			end
		end
		table.sort(recent, function(a: Entry, b: Entry)
			return a.played > b.played
		end)
	end
	for _, one in shortcuts.commands do
		if one.id ~= "find" and (one.when == nil or one.when()) then
			local e = entry(`do-{one.id}`, one.title, "")
			e.icon, e.keys, e.run = one.icon, one.keys, one.run
			table.insert(all, e)
		end
	end
	return all, recent
end

-- How well a name answers what was typed, less is better, or nil: it starts
-- with it, one of its words does, or it has it somewhere.
local function rank(one: Entry, find: string, words: { string }): number?
	if one.low:sub(1, #find) == find then
		return if #one.low == #find then 0 else 1
	end
	local worst = 2
	for _, word in words do
		local at = one.low:find(word, 1, true)
		if not at then
			if one.line and one.line:lower():find(word, 1, true) then
				worst = 5
				continue
			end
			return nil
		end
		if at > 1 and one.low:sub(at - 1, at - 1):find("[%w\128-\255]") then
			worst = math.max(worst, 4)
		end
	end
	return if one.run then worst + 0.5 else worst
end

type Found = { one: Entry, rank: number, place: number }

local function search(all: { Entry }, find: string): { Entry }
	local words = {}
	for word in find:gmatch("%S+") do
		table.insert(words, word)
	end
	local found: { Found } = {}
	for i, one in all do
		local r = rank(one, find, words)
		if r then
			table.insert(found, { one = one, rank = r, place = i })
		end
	end
	table.sort(found, function(a: Found, b: Found)
		if a.rank ~= b.rank then
			return a.rank < b.rank
		elseif a.one.played ~= b.one.played then
			return a.one.played > b.one.played
		end
		return a.place < b.place
	end)
	local out = {}
	for i = 1, math.min(#found, MOST) do
		out[i] = found[i].one
	end
	return out
end

-- A link to something on Spotify, pasted in.
local function link(text: string): string?
	local kind, id = text:match("^spotify:(%a+):(%w+)$")
	if not kind then
		local path = text:match("^https?://open%.spotify%.com/([^?#]+)")
		if path then
			kind, id = path:match("(%a+)/(%w+)$")
		end
	end
	return if kind and SAYS[kind] then `spotify:{kind}:{id}` else nil
end

local Palette = ui.component(function(): Node
	local text = ui.use_state("")
	local all: { Entry }, recent: { Entry } = {}, {}
	local turn = ui.use_state(0)
	ui.effect(function()
		all, recent = gather()
		turn:add(1)
	end)
	local here: { [string]: Entry } = {}
	local shown = ui.computed(function(): { finder.Item }
		turn:get()
		local typed = (text:get():match("^%s*(.-)%s*$") :: any) :: string
		local list: { Entry }
		if typed == "" then
			list = table.move(recent, 1, math.min(#recent, 8), 1, {})
			for _, one in all do
				if one.run then
					table.insert(list, one)
				end
			end
		else
			local to = link(typed)
			list = {}
			if to then
				local one = entry("link", "Open this link", "Link")
				one.uri, one.kind, one.icon = to, to:match("^spotify:(%a+):"), "chevron"
				table.insert(list, one)
			end
			for _, one in search(all, typed:lower()) do
				table.insert(list, one)
			end
			if not to then
				local one = entry("search", `Search Spotify for “{typed}”`, "")
				one.icon = "search"
				one.run = function()
					top_bar.text:set(typed)
					nav.open(B.SEARCH)
				end
				table.insert(list, one)
			end
		end
		here = {}
		local out = {}
		for i, one in list do
			here[one.id] = one
			out[i] = {
				id = one.id,
				label = if one.says ~= "" then `{one.name}, {one.says}` else one.name,
				name = one.name,
				line = one.line,
				image = one.image,
				round = one.round,
				icon = one.icon,
				own = one.kind,
				says = one.says,
				keys = one.keys,
				act = one.run ~= nil or one.id == "link",
			}
		end
		return out
	end)
	local function choose(item: any, held: { cmd: boolean? })
		local one = here[item.id]
		if not one then
			return
		end
		shortcuts.palette:set(false)
		if one.run then
			-- Once this has gone, so that a field it opens keeps the keys.
			local run = one.run
			ui.after(0, run)
		elseif one.uri then
			local song = one.kind == "song" or one.kind == "track" or one.kind == "episode"
			if song or held.cmd then
				now.toggle(one.uri, if song then "song" else one.kind)
			else
				nav.open(one.uri)
			end
		end
	end
	local out: any = { w_full = true }
	local parts = finder.view({
			id = "palette",
			label = "Find playlists, albums, artists and commands",
			text = text,
			items = shown,
			height = 46,
			most = 9,
			around = TOP,
			none = function()
				return "Nothing found"
			end,
			choose = choose,
			row = function(item: any, live: any)
				return ui.row {
					w_full = true,
					gap = 12,
					items = "center",
					if item.act
						then ui.row {
							w = 32,
							h = 32,
							shrink = 0,
							items = "center",
							justify = "center",
							Icon { item.icon or "chevron", size = 17, color = "$text.secondary" },
						}
						else Cover {
							src = function()
								return live:get().image
							end,
							size = 32,
							rounded = if item.round then 16 else 5,
							icon = item.icon,
							own = item.own,
						},
					ui.text {
						function()
							return live:get().name
						end,
						literal = true,
						shrink = 1,
						min_w = 0,
						max_w = "70%",
						truncate = true,
						text_size = "$type.14",
						weight = 500,
					},
					ui.text {
						function()
							return live:get().line or ""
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
					if item.keys and #item.keys > 0
						then shortcuts.keys(item.keys)
						else ui.text { item.says, shrink = 0, text_size = "$type.12.5", color = "$text.tertiary" },
				}
			end,
		} :: finder.Props)
	for i, node in parts do
		out[i] = node
	end
	return ui.column(out)
end)

function M.open()
	shortcuts.palette:set(true)
	-- What the sidebar has not asked for yet is read once.
	local has: any = B.library:peek() or {}
	if library.more:peek() then
		for _, kind in { "albums", "artists", "shows" } do
			if has[kind] == nil and not (has.failed and has.failed[kind]) then
				B.send("library_shown", { kind = kind })
			end
		end
	end
end

function M.view(): Node
	return ui.modal {
		open = shortcuts.palette,
		label = "Find anything",
		placement = { x = "center", y = "start", inset = TOP },
		w = 620,
		p = 0,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = function()
			return Palette {}
		end,
	}
end

return M
