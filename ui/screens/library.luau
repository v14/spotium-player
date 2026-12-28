-- What the listener's library holds, as every part of the window reads it:
-- Liked Songs and the playlists, and the saved albums, artists and podcasts.

local B = require("../bridge")

local M = {}

M.LIKED = {
	id = "liked",
	uri = B.LIKED,
	name = "Liked Songs",
	depth = 0,
	folder = false,
} :: B.Playlist

M.LOCAL = {
	id = "local-files",
	uri = B.LOCAL,
	name = "Local Files",
	depth = 0,
	folder = false,
} :: B.Playlist

-- Whether there are files of the listener's own to list.
function M.has_files(): boolean
	local files = B.local_files:get()
	return files ~= nil and files.here
end

-- A row of the library: a playlist, a folder, an album or an artist.
export type Item = {
	id: string,
	uri: string,
	name: string,
	image: string?,
	owner: string?,
	depth: number,
	folder: boolean,
	-- What it says under its name, when that is not a playlist's owner.
	line: string?,
	round: boolean?,
	mine: boolean?,
	-- When it was added and played last, where the app knows.
	added: number?,
	played: number?,
	-- It holds the place of one that is on its way.
	waiting: boolean?,
}

-- Everything mixed, or one kind of it.
export type Kind = "all" | "playlists" | "albums" | "artists" | "shows"

export type About = { kind: Kind, label: string, none: string, hint: string, find: string }

local EVERYTHING: About = {
	kind = "all",
	label = "Your Library",
	none = "Nothing",
	hint = "Playlists you make and what you save show up here.",
	find = "Search in Your Library",
}

-- The kinds a chip stands for, in their order.
M.KINDS = {
	{ kind = "playlists", label = "Playlists", none = "No playlists", hint = "Playlists you make or save show up here.", find = "Search in Playlists" },
	{ kind = "shows", label = "Podcasts", none = "No podcasts", hint = "Podcasts you follow show up here.", find = "Search in Podcasts" },
	{ kind = "albums", label = "Albums", none = "No albums", hint = "Albums you save show up here.", find = "Search in Albums" },
	{ kind = "artists", label = "Artists", none = "No artists", hint = "Artists you follow show up here.", find = "Search in Artists" },
} :: { About }

function M.about(kind: Kind): About
	for _, one in M.KINDS do
		if one.kind == kind then
			return one
		end
	end
	return EVERYTHING
end

type Block = { key: string, at: number, place: number, items: { Item } }

export type Order = "recent" | "added" | "name" | "owner" | "custom"

-- As Spotify has them: Recents where nothing was chosen, and the order one
-- made by hand last.
M.ORDERS = {
	{ by = "recent", label = "Recents" },
	{ by = "added", label = "Recently added" },
	{ by = "name", label = "Alphabetical" },
	{ by = "owner", label = "Creator" },
	{ by = "custom", label = "Custom order" },
} :: { { by: Order, label: string } }

-- Whose playlists show, from the chips after Playlists.
export type By = "all" | "you" | "spotify"
M.by = ui.state("library-by", "all" :: By)
M.BY = {
	{ by = "you", label = "By you" },
	{ by = "spotify", label = "By Spotify" },
} :: { { by: By, label: string } }

local TIMES: { [string]: boolean } = { recent = true, added = true }

-- When a row counts as used, for an order by time: opened or added last.
local function time_of(item: Item, order: Order): number
	local added = item.added or 0
	return if order == "recent" then math.max(added, item.played or 0) else added
end

local function matches(item: Item, text: string): boolean
	return item.name:lower():find(text, 1, true) ~= nil
		or (item.line or item.owner or ""):lower():find(text, 1, true) ~= nil
end

local WAITING: { Item } = {}
for i = 1, 8 do
	WAITING[i] = { id = `waiting-{i}`, uri = "", name = "", depth = 0, folder = false, waiting = true }
end

-- Who made it, without the “Album · ” a card says before that.
local function maker(line: string?): string?
	return if line then line:match("^%u%l+ · (.+)$") or line else nil
end

local function of(card: B.Card): Item
	return {
		-- Kinds stand in one list, so what tells them apart is the whole uri.
		id = card.uri,
		uri = card.uri,
		name = card.title,
		image = card.image,
		owner = maker(card.subtitle),
		depth = 0,
		folder = false,
		line = card.subtitle or "",
		round = card.round,
		added = card.added,
		played = card.played,
	}
end

local function all(cards: { B.Card }?): { Item }
	local out: { Item } = {}
	for i, card in cards or {} do
		out[i] = of(card)
	end
	return out
end

-- Whether the app can read more than the playlists.
M.more = ui.state("library-more", false)

-- Whether reading one kind went wrong.
function M.failed(kind: Kind): boolean
	local library: B.Library? = B.library:get()
	-- All of it stands on the playlists; what else is missing says so under
	-- its own chip.
	kind = if kind == "all" then "playlists" else kind
	return library ~= nil and library.failed ~= nil and library.failed[kind] == true and (library :: any)[kind] == nil
end

local function saved(kind: Kind)
	return ui.computed(function(): { Item }
		local library: any = B.library:get()
		if library and library[kind] then
			return all(library[kind])
		end
		return if M.failed(kind) then {} else WAITING
	end)
end
local kept: { [string]: any } = { albums = saved("albums"), artists = saved("artists"), shows = saved("shows") }

-- All of it: what is read so far, so that a slow list holds up no other.
kept.all = ui.computed(function(): { Item }
	local library: any = B.library:get() or {}
	local out: { any } = table.clone(B.playlists:get())
	for _, kind in { "albums", "artists", "shows" } do
		if library[kind] then
			local more = kept[kind]:get()
			table.move(more, 1, #more, #out + 1, out)
		end
	end
	return out
end)

-- Every row of one kind; places held for them until they are read.
function M.items(kind: Kind): { Item }
	local list = kept[kind]
	return if list then list:get() else B.playlists:get() :: { any }
end

-- Asks for one kind, or for all, which the app then keeps up to date.
-- Whether it can read them at all.
function M.read(kind: Kind): boolean
	if kind ~= "all" then
		return B.offer("library_shown", { kind = kind })
	end
	local can = B.offer("library_shown", { kind = "albums" })
	if can then
		B.offer("library_shown", { kind = "artists" })
		B.offer("library_shown", { kind = "shows" })
	end
	return can
end

-- Whether a kind has a chip: until it is known to be empty.
function M.has(kind: Kind): boolean
	local library: any = B.library:get()
	if kind == "playlists" then
		return true
	end
	return M.more:get() and not (library and library[kind] and #library[kind] == 0)
end

-- Whose playlists there are to tell apart: one's own only beside others'.
local whose = ui.computed(function(): string
	local mine, others, spotify = false, false, false
	for _, item in B.playlists:get() do
		if not item.folder then
			mine = mine or item.mine == true
			others = others or item.mine == false
			spotify = spotify or item.owner == "Spotify"
		end
	end
	return (if mine and others then "you " else "") .. (if spotify then "spotify" else "")
end)
function M.has_by(by: By): boolean
	return whose:get():find(by, 1, true) ~= nil
end

-- Whether one kind can be put in an order: artists have no creator, only
-- the playlists have an order made by hand, and when things were added only
-- counts where the app knows it.
function M.can(kind: Kind, by: Order): boolean
	if by == "added" then
		return M.knows(kind, "added")
	elseif by == "custom" then
		return kind == "playlists"
	end
	return by ~= "owner" or kind ~= "artists"
end

-- Whether any row of a kind has a time.
function M.knows(kind: Kind, time: "added" | "played"): boolean
	for _, item in M.items(kind) do
		if (item :: any)[time] then
			return true
		end
	end
	return false
end

-- Each kind keeps the order chosen for it. What was chosen for all of them
-- before that stands until then.
local before = ui.persist("library-order", "library")
local chosen = ui.persist("library-orders", {} :: { [string]: Order })

function M.order(kind: Kind): Order
	local by = chosen:get()[kind] or before:get()
	return if by == "library" or not M.can(kind, by :: Order) then "recent" else by :: Order
end

-- The kinds whose order runs the other way.
local turned = ui.persist("library-orders-turned", {} :: { [string]: boolean })

-- Whether an order can run both ways: the one made by hand has one.
function M.turns(by: Order): boolean
	return by ~= "custom"
end

function M.turned(kind: Kind): boolean
	return turned:get()[kind] == true and M.turns(M.order(kind))
end

-- Which way it runs, in words.
function M.way(kind: Kind): string
	local by, back = M.order(kind), M.turned(kind)
	if by == "custom" then
		return ""
	elseif TIMES[by] then
		return if back then "Oldest first" else "Newest first"
	end
	return if back then "Z to A" else "A to Z"
end

-- Chosen again, an order turns round, as in Spotify.
function M.set_order(kind: Kind, by: Order)
	local back = M.order(kind) == by and M.turns(by) and not M.turned(kind)
	ui.batch(function()
		turned:update(function(kinds)
			local out = table.clone(kinds)
			out[kind] = if back then true else nil
			return out
		end)
		chosen:update(function(orders)
			local out = table.clone(orders)
			out[kind] = by
			return out
		end)
	end)
end

function M.order_name(kind: Kind): string
	local by = M.order(kind)
	for _, one in M.ORDERS do
		if one.by == by then
			return one.label
		end
	end
	return M.ORDERS[1].label
end

-- What `by` leaves of the playlists, and the folders that have one of them.
function M.whose(items: { Item }, by: By): { Item }
	if by == "all" or items == WAITING then
		return items
	end
	local back: { Item } = {}
	-- Whether something at a depth stays, of what the next folder above holds.
	local stays: { [number]: boolean } = {}
	for i = #items, 1, -1 do
		local item = items[i]
		local keep = if by == "you" then item.mine == true or item.uri == B.LIKED else item.owner == "Spotify"
		if item.folder then
			keep = stays[item.depth + 1] == true
			stays[item.depth + 1] = nil
		end
		if keep then
			stays[item.depth] = true
			table.insert(back, item)
		end
	end
	local out = {}
	for i = #back, 1, -1 do
		table.insert(out, back[i])
	end
	return out
end

-- The rows whose name or owner has `text`, folders left out, and those that
-- start with it first.
function M.find(text: string, kind: Kind): { Item }
	text = text:lower()
	local first, rest = {} :: { Item }, {} :: { Item }
	local function look(item: Item)
		if not item.folder and matches(item, text) then
			table.insert(if item.name:lower():sub(1, #text) == text then first else rest, item)
		end
	end
	if kind == "all" or kind == "playlists" then
		look(M.LIKED :: Item)
		if M.has_files() then
			look(M.LOCAL :: Item)
		end
	end
	for _, item in M.items(kind) do
		if item.waiting then
			return WAITING
		end
		look(item)
	end
	return table.move(rest, 1, #rest, #first + 1, first)
end

-- `items` in `order`: what lies side by side is sorted, a folder with all
-- that is in it, and nothing leaves its folder. `turned`, it runs the other
-- way; what has no time stays last.
function M.sorted(items: { Item }, order: Order, turned: boolean?): { Item }
	if order == "custom" or items == WAITING then
		return items
	end
	local at = 1
	local function key(item: Item): string
		return if TIMES[order] then "" elseif order == "owner" then `{(item.owner or ""):lower()}\0{item.name:lower()}` else item.name:lower()
	end
	-- The newest in a folder is the folder's.
	local function newest(block: { Item }): number
		local at = 0
		if TIMES[order] then
			for _, item in block do
				at = math.max(at, time_of(item, order))
			end
		end
		return at
	end
	local function level(depth: number, out: { Item })
		local blocks: { Block } = {}
		while at <= #items and items[at].depth >= depth do
			local item = items[at]
			at += 1
			local block = { item }
			if item.folder then
				level(item.depth + 1, block)
			end
			table.insert(blocks, { key = key(item), at = newest(block), place = #blocks, items = block })
		end
		table.sort(blocks, function(a: Block, b: Block)
			if a.at ~= b.at then
				if a.at == 0 or b.at == 0 then
					return a.at > b.at
				end
				return (a.at > b.at) ~= (turned == true)
			end
			if a.key == b.key then
				return a.place < b.place
			end
			return (a.key < b.key) ~= (turned == true)
		end)
		for _, block in blocks do
			table.move(block.items, 1, #block.items, #out + 1, out)
		end
	end
	local out = {}
	level(0, out)
	return out
end

-- What is pinned comes first, in the order it was pinned in, and a folder
-- with all that is in it.
function M.pinned_first(items: { Item }): { Item }
	local mine: B.Account? = B.account:get()
	local pins = if mine then mine.pins else nil
	if pins == nil or #pins == 0 or (items[1] and items[1].waiting) then
		return items
	end
	local blocks: { { Item } } = {}
	local rest: { Item } = {}
	local into = rest
	for _, item in items do
		if item.depth == 0 then
			local i = table.find(pins, if item.folder then item.id else item.uri)
			into = rest
			if i then
				into = {}
				blocks[i] = into
			end
		end
		table.insert(into, item)
	end
	local out: { Item } = {}
	for i = 1, #pins do
		if blocks[i] then
			table.move(blocks[i], 1, #blocks[i], #out + 1, out)
		end
	end
	return table.move(rest, 1, #rest, #out + 1, out)
end

-- A kind as it shows where nothing is searched for: the pins, Liked Songs
-- after them unless they are pinned too, and the rest in its order.
function M.arranged(kind: Kind, items: { Item }): { Item }
	local order, back = M.order(kind), M.turned(kind)
	if kind ~= "all" and kind ~= "playlists" then
		return M.pinned_first(M.sorted(items, order, back))
	end
	local all = { M.LIKED :: Item }
	if M.has_files() and (kind == "all" or M.by:get() ~= "spotify") then
		table.insert(all, M.LOCAL :: Item)
	end
	for _, item in M.sorted(if kind == "playlists" then M.whose(items, M.by:get()) else items, order, back) do
		if item.uri ~= B.LIKED then
			table.insert(all, item)
		end
	end
	return M.pinned_first(all)
end

-- What is in the folder `id`, as if it lay at the top; nil without such a
-- folder.
function M.inside(items: { Item }, id: string): { Item }?
	local out: { Item }? = nil
	local top = 0
	for _, item in items do
		if out then
			if item.depth <= top then
				break
			end
			local inner = table.clone(item)
			inner.depth -= top + 1
			table.insert(out, inner)
		elseif item.folder and item.id == id then
			out, top = {}, item.depth
		end
	end
	return out
end

-- What a folder holds, by its id: “4 playlists”, “2 playlists, 1 folder”.
local holds = ui.computed(function(): { [string]: string }
	local out: { [string]: string } = {}
	local counts: { [string]: { lists: number, folders: number } } = {}
	local over: { string } = {}
	for _, item in B.playlists:get() do
		local parent = if item.depth > 0 then counts[over[item.depth]] else nil
		if item.folder then
			over[item.depth + 1] = item.id
			counts[item.id] = { lists = 0, folders = 0 }
		end
		if parent then
			if item.folder then
				parent.folders += 1
			else
				parent.lists += 1
			end
		end
	end
	local function many(n: number, one: string): string
		return if n == 1 then `1 {one}` else `{n} {one}s`
	end
	for id, n in counts do
		out[id] = if n.folders == 0
			then many(n.lists, "playlist")
			elseif n.lists == 0 then many(n.folders, "folder")
			else `{many(n.lists, "playlist")}, {many(n.folders, "folder")}`
	end
	return out
end)
function M.holds(id: string): string
	return holds:get()[id] or "Folder"
end

-- What anything in the library is called, by its uri.
function M.name(uri: string): string?
	if uri == B.LIKED then
		return M.LIKED.name
	elseif uri == B.LOCAL then
		return M.LOCAL.name
	end
	for _, kind in { "playlists", "albums", "artists", "shows" } :: { Kind } do
		for _, item in M.items(kind) do
			if item.uri == uri then
				return item.name
			end
		end
	end
	return nil
end

return M
