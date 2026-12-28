-- The demo's answers for what the quick ways ask: play next, whole albums
-- in the queue, the question about songs a playlist has, hidden songs,
-- and covers (docs/bridge/keeps.md).

local B = require("../bridge")
local data = require("./data")
local world = require("./world")

type Answers = { [string]: (arg: any) -> () }

export type Host = {
	-- What the listener put in the queue, first to last.
	queued: { { id: string, row: B.Row } },
	write_queue: () -> (),
	song: (uri: string) -> B.Row,
	songs: (from: data.Source) -> { B.Row },
	later: (ms: number, run: () -> ()) -> () -> (),
	notice: (text: string, tone: "info" | "error") -> (),
	patch_page: (changes: any) -> (),
	rearrange: () -> (),
	set_playlist: (uri: string, changes: any) -> (),
}

local DAY = 86400000

-- When things were played and added, for the library's orders.
local function dates()
	local today = os.time() * 1000
	for i, item in data.playlists do
		local any_item: any = item
		if not item.folder then
			any_item.played = if i % 5 == 0 then nil else today - (i * 7 % 11) * DAY
			any_item.added = today - (i * 13 % 29 + 1) * DAY
		end
	end
	for _, cards in world.library do
		for i, card in cards do
			local any_card: any = card
			any_card.played = if i % 3 == 0 then nil else today - (i * 5 % 17) * DAY - i * 1000
			any_card.added = today - (i * 11 % 40 + 1) * DAY
		end
	end
	for uri, from in data.sources do
		if from.page.kind == "playlist" and not from.page.can_edit then
			(from.page :: any).can_hide = true
		end
	end
end

return function(answers: Answers, host: Host)
	dates()
	local count = 0

	local function rows(uri: string): { B.Row }
		if uri:find("^spotify:album:") then
			local from = world.source(uri)
			return if from then host.songs(from) else {}
		end
		return { host.song(uri) }
	end

	-- Puts songs in the queue, at its head or its end.
	local function queue(arg: any, at: number)
		local uris: { string } = arg.uris or { arg.uri }
		local n = 0
		for _, uri in uris do
			for _, row in rows(uri) do
				count += 1
				table.insert(host.queued, at + n, { id = `k-{count}`, row = row })
				n += 1
			end
		end
		host.write_queue()
		host.notice(if n == 1 then "Added to the queue" else `Added {n} songs to the queue`, "info")
	end
	answers.queue_next = function(arg)
		queue(arg, 1)
	end
	answers.queue_add = function(arg)
		queue(arg, #host.queued + 1)
	end
	answers.queue_save = function(arg)
		local uris = {}
		local p = B.player:peek()
		if p then
			table.insert(uris, p.uri)
		end
		for _, one in B.queue:peek() do
			table.insert(uris, one.uri)
		end
		answers.playlist_new({ name = arg.name or os.date("%d %B %Y"), uris = uris })
	end

	-- One question at a time; the next waits for the answer.
	local put = answers.playlist_add
	type Waiting = { uri: string, before: string?, uris: { string }, new: { string }, ask: B.Duplicate }
	local waiting: { Waiting } = {}
	local function inside(from: data.Source): { [string]: boolean }
		local has: { [string]: boolean } = {}
		for _, row in host.songs(from) do
			has[row.uri :: string] = true
		end
		return has
	end
	local held: { string }? = nil
	local function hold()
		local holding: { [string]: number } = {}
		for uri, from in if held then data.sources else {} do
			local has = if from.page.can_edit then inside(from) else {}
			for _, song in held or {} do
				if has[song] then
					holding[uri] = (holding[uri] or 0) + 1
				end
			end
		end
		B.holding:set(if held then holding else nil)
	end
	local function add(arg: any)
		put(arg)
		hold()
	end
	answers.add_shown = function(arg)
		held = if arg then arg.uris else nil
		hold()
	end
	answers.playlist_add = function(arg)
		if arg.playlists then
			for _, uri in arg.playlists do
				answers.playlist_add { uri = uri, uris = arg.uris }
			end
			return
		end
		local from = data.sources[arg.uri]
		if from == nil then
			return
		end
		local has = inside(from)
		local new: { string }, names: { string } = {}, {}
		for _, uri in arg.uris do
			if has[uri] then
				table.insert(names, host.song(uri).name :: string)
			else
				table.insert(new, uri)
			end
		end
		if #names == 0 then
			add(arg)
			return
		end
		table.insert(waiting, {
			uri = arg.uri,
			before = arg.before,
			uris = arg.uris,
			new = new,
			ask = { uri = arg.uri, name = from.page.title, have = #names, total = #arg.uris, songs = names },
		} :: any)
		if #waiting == 1 then
			B.duplicate:set(waiting[1].ask)
		end
	end
	answers.duplicate_answer = function(arg)
		local one = table.remove(waiting, 1)
		B.duplicate:set(if waiting[1] then waiting[1].ask else nil)
		if one and arg.add ~= "none" then
			local uris = if arg.add == "all" then one.uris else one.new
			if #uris > 0 then
				add({ uri = one.uri, uris = uris, before = one.before })
			end
		end
	end

	answers.song_hide = function(arg)
		local page = B.page:peek()
		local from = if page then data.sources[page.uri] else nil
		if from == nil then
			return
		end
		local all = host.songs(from)
		for i, row in all do
			if row.uri == arg.uri then
				local changed: any = table.clone(row)
				changed.hidden = arg.on or nil
				all[i] = changed
			end
		end
		host.rearrange()
		host.notice(if arg.on then "Hidden in this playlist" else "Shown again", "info")
	end

	answers.cover_choose = function(arg)
		B.cover:set({ uri = arg.uri, status = "choosing" })
		host.later(500, function()
			local now = B.cover:peek()
			if now and now.uri == arg.uri then
				B.cover:set({ uri = arg.uri, status = "ready", image = arg.path or data.cover(22) })
			end
		end)
	end
	answers.cover_save = function()
		local now = B.cover:peek()
		if now == nil then
			return
		end
		local sending: any = table.clone(now)
		sending.status = "sending"
		B.cover:set(sending)
		host.later(900, function()
			local from = data.sources[now.uri]
			if from then
				from.page.image = now.image
			end
			host.set_playlist(now.uri, { image = now.image })
			local page = B.page:peek()
			if page and page.uri == now.uri then
				host.patch_page({ image = now.image })
			end
			B.cover:set(nil)
		end)
	end
	answers.cover_drop = function()
		B.cover:set(nil)
	end
end
