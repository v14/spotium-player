-- The demo's stand-in for the app: it answers the actions of
-- docs/bridge.md with invented songs, and takes its time about it as
-- Spotify does.

local B = require("../bridge")
local background = require("./background")
local data = require("./data")
local local_files = require("./local")
local places = require("./places")
local players = require("./players")
local settings = require("./settings")
local world = require("./world")

local M = {}

local CHUNK = 100

-- What answers later. A timer made while a screen is drawn would go with
-- that screen, as the app's own answers don't, so the demo keeps the time.
type Due = { at: number, run: () -> () }
local dues: { Due } = {}
local TICK, clock = 20, 0

local function later(ms: number, run: () -> ()): () -> ()
	local due = { at = clock + ms, run = run }
	table.insert(dues, due)
	return function()
		local i = table.find(dues, due)
		if i then
			table.remove(dues, i)
		end
	end
end

ui.every(TICK, function()
	clock += TICK
	for _, due in table.clone(dues) do
		local i = table.find(dues, due)
		if i and due.at <= clock then
			table.remove(dues, i)
			ui.batch(due.run)
		end
	end
end)

local source: data.Source? = nil
-- Every song of the open page, and those its filter and order leave.
local all: { B.Row } = {}
local view: { B.Row } = {}
local asked: { [number]: boolean } = {}
local opened: { [string]: boolean } = {}
-- Goes up when the page's songs change: late answers are dropped by it.
local round = 0
local notices = 0

local function notice(text: string, tone: "info" | "error")
	notices += 1
	B.notice:set({ id = tostring(notices), text = text, tone = tone })
end

local function clone(row: B.Row, changes: any): B.Row
	local out: any = table.clone(row)
	for key, value in changes do
		out[key] = value
	end
	return out
end

-- The songs in the page's order, those that pass its filter.
local function arrange(page: B.Page): { B.Row }
	local out = {}
	local text = page.filter:lower()
	for _, row in all do
		if text == "" or ((row.name :: string) .. "\0" .. (row.artists :: string) .. "\0" .. (row.album or "")):lower():find(text, 1, true) then
			table.insert(out, row)
		end
	end
	local field = ({ title = "name", artist = "artists", album = "album", duration = "duration_ms" } :: any)[page.sort]
	if field then
		table.sort(out, function(a: any, b: any)
			if a[field] == b[field] then
				return a.position < b.position
			end
			return a[field] < b[field]
		end)
	end
	if page.sort == "added" then
		table.sort(out, function(a: any, b: any)
			local x, y = data.age[a.id], data.age[b.id]
			return if x == y then a.position > b.position else x > y
		end)
	end
	if page.descending and page.sort ~= "custom" then
		for i = 1, #out // 2 do
			out[i], out[#out - i + 1] = out[#out - i + 1], out[i]
		end
	end
	return out
end

-- The songs of a page, as Spotify would send them. Liked Songs come newest
-- first, and all of them are liked.
local function songs(from: data.Source, seed: number, count: number): { B.Row }
	local out = data.songs(seed, count)
	if from.page.kind == "liked" then
		table.sort(out, function(a: B.Row, b: B.Row)
			local x, y = data.age[a.id], data.age[b.id]
			return if x == y then a.position < b.position else x < y
		end)
		for i, row in out do
			row.position = i - 1
			row.liked = true
		end
	end
	world.finish(from, out)
	return out
end

-- Show `view`: what is not there yet as skeletons.
local function show(ready: (index: number) -> boolean)
	local rows: { B.Row } = table.create(#view) :: any
	for i, row in view do
		rows[i] = if ready(i) then row else { id = row.id, position = row.position, loaded = false }
	end
	B.rows:set(rows)
end

local function shown(first: number, last: number)
	local mine = round
	for chunk = first // CHUNK, last // CHUNK do
		if not asked[chunk] then
			asked[chunk] = true
			later(260 + (chunk * 137) % 300, function()
				if mine ~= round then
					return
				end
				ui.batch(function()
					for i = chunk * CHUNK + 1, math.min((chunk + 1) * CHUNK, #view) do
						B.rows:set_key(i, view[i])
					end
				end)
			end)
		end
	end
end

local function length(rows: { B.Row }): number
	local ms = 0
	for _, row in rows do
		ms += row.duration_ms or 0
	end
	return ms
end

local function patch_page(changes: any)
	local page = B.page:peek()
	if page then
		B.page:set(clone(page :: any, changes) :: any)
	end
end

-- Where one has been, and which of it shows.
local trail: { string } = {}
local spot = 0

local function show_page(uri: string)
	local from = world.source(uri)
	round += 1
	B.nav:set({ back = spot > 1, forward = spot < #trail, uri = uri })
	places.moved(uri)
	if from and from.dj then
		-- No list: its songs are only what plays.
		source = from
		all = songs(from, from.seed, from.count)
		view = all
		B.page:set(clone(from.page :: any, { is_dj = true, total = 0, loading = false }) :: any)
		B.rows:set({})
		B.chips:set(nil)
		return
	end
	if from == nil then
		source = nil
		all, view = {}, {}
		B.page:set(nil)
		B.rows:set({})
		B.chips:set(nil)
		return
	end
	local mine = round
	source = from
	all, view, asked = {}, {}, {}
	ui.batch(function()
		B.page:set(table.clone(from.page))
		B.rows:set({})
		B.chips:set(nil)
		if from.artist == nil or B.artist:peek() == nil or (B.artist:peek() :: B.Artist).uri ~= uri then
			B.artist:set(nil)
		end
	end)
	later(if opened[uri] then 60 else 420, function()
		if mine ~= round then
			return
		end
		if from.fails and not opened[uri] then
			opened[uri] = true
			patch_page({ loading = false, error = "Spotify did not answer in time." })
			return
		end
		opened[uri] = true
		all = from.rows or songs(from, from.seed, from.count)
		from.rows = all
		view = arrange(from.page)
		ui.batch(function()
			B.artist:set(from.artist)
			patch_page({ loading = false, duration_ms = length(all) })
			B.chips:set(from.chips)
			-- A small page comes whole; a long one in parts.
			show(function(i)
				return from.count <= CHUNK and i <= CHUNK
			end)
		end)
	end)
end

-- Reads the open page once more.
local function again()
	local page = B.page:peek()
	if page then
		show_page(page.uri)
	end
end

local function open(uri: string)
	local place = uri == B.HOME or uri == B.SEARCH or places.kind(uri) ~= nil
	if not place and world.source(uri) == nil then
		notice("The demo has nothing to show there.", "info")
		return
	end
	if trail[spot] ~= uri then
		for i = #trail, spot + 1, -1 do
			trail[i] = nil
		end
		spot += 1
		trail[spot] = uri
	end
	ui.batch(function()
		show_page(uri)
	end)
end

-- Playing ---------------------------------------------------------------

local list: { B.Row } = {}
local place = 0
local context: string? = nil
local stamp = 0
local since, at, running = 0, 0, false
local ending: (() -> ())? = nil
local go: (step: number) -> ()

local function here(): number
	return at + (if running then (ui.now() - since) * players.rate() else 0)
end

local function write_position(ms: number, run: boolean)
	stamp += 1
	at, since, running = ms, ui.now(), run
	B.position:set({ ms = ms, stamp = stamp, running = run, rate = players.rate() })
	if ending then
		ending()
		ending = nil
	end
	local p = B.player:peek()
	if run and p then
		ending = later(math.max(p.duration_ms - ms, 0) / players.rate(), function()
			ending = nil
			if p["repeat"] == "one" then
				write_position(0, true)
			else
				go(1)
			end
		end)
	end
end

local function patch_player(changes: any)
	local p = B.player:peek()
	if p then
		B.player:set(clone(p :: any, changes) :: any)
	end
end

local starts = 0

type Added = { id: string, row: B.Row }

-- What comes after the song: what the listener put there, then the list.
local mine: { Added } = {}
local added = 0
-- The songs of `list` the listener took out of its order.
local taken: { of: any, [number]: boolean } = { of = nil }
local function write_queue()
	if taken.of ~= list then
		taken = { of = list }
	end
	local out: { B.Queued } = {}
	local function add(row: B.Row, id: string, queued: boolean)
		table.insert(out, {
			id = id,
			uri = row.uri :: string,
			name = row.name :: string,
			artists = row.artists :: string,
			artist_uri = row.artist_uri,
			by = row.by,
			album_uri = row.album_uri,
			image = row.image,
			liked = row.liked,
			explicit = row.explicit,
			duration_ms = row.duration_ms :: number,
			queued = queued,
		})
	end
	for _, one in mine do
		add(one.row, one.id, true)
	end
	local p = B.player:peek()
	local i = place
	for _ = 1, math.min(#list - 1, 30) do
		i = if p and p.shuffling ~= "off" then (i * 31 + 7) % #list + 1 else i % #list + 1
		if list[i].playable ~= false and not taken[i] then
			add(list[i], `n-{i}`, false)
		end
	end
	B.queue:set(out)
end

-- What was heard, the newest first: a few to begin with.
local plays = 0
local function write_heard(row: B.Row)
	local old: { B.Queued } = B.heard:peek() or {}
	if old[1] and old[1].uri == row.uri then
		return
	end
	plays += 1
	local out: { B.Queued } = {
		{
			id = `h-{plays}`,
			uri = row.uri :: string,
			name = row.name :: string,
			artists = row.artists :: string,
			artist_uri = row.artist_uri,
			by = row.by,
			album_uri = row.album_uri,
			image = row.image,
			liked = row.liked,
			explicit = row.explicit,
			duration_ms = row.duration_ms :: number,
			queued = false,
		},
	}
	for i = 1, math.min(#old, 49) do
		table.insert(out, old[i])
	end
	B.heard:set(out)
end
for _, row in data.songs(77, 9) do
	write_heard(row)
end

local words_shown = false

local function write_lyrics()
	local p = B.player:peek()
	if not words_shown or not p then
		return
	end
	local uri = p.uri
	B.lyrics:set({ uri = uri, status = "loading", synced = false, lines = {} })
	later(500, function()
		local now = B.player:peek()
		if now and now.uri == uri then
			B.lyrics:set(players.words(world.lyrics(uri, now.duration_ms)))
		end
	end)
end

local wish: any = nil
local NOBODY = { playing = true, shuffling = "off", smart = false, ["repeat"] = "off", volume = 0.62 }

local function start(row: B.Row)
	starts += 1
	local mine = starts
	local old: any = B.player:peek() or NOBODY
	local page = B.page:peek()
	local from = if context then data.sources[context] else nil
	local is_dj = from ~= nil and from.dj == true
	local talks = is_dj and place % 3 == 1
	-- DJ has an order of its own, and what was set before comes back.
	if is_dj and not old.is_dj then
		wish = { shuffling = old.shuffling, smart = old.smart, ["repeat"] = old["repeat"] }
	end
	local order: any = if is_dj then { shuffling = "off", smart = false, ["repeat"] = "off" } elseif old.is_dj then wish else old
	ui.batch(function()
		B.player:set({
			uri = row.uri :: string,
			row = if page and page.uri == context then row.id else nil,
			context = context,
			name = row.name :: string,
			artists = row.artists :: string,
			artist_uri = row.artist_uri,
			by = row.by,
			album = row.album,
			album_uri = row.album_uri,
			episode = players.episode(row.uri),
			image = row.image,
			large_image = row.image,
			color = world.color(row.image),
			duration_ms = row.duration_ms :: number,
			playing = true,
			waiting = false,
			shuffling = order.shuffling,
			smart = order.smart,
			["repeat"] = order["repeat"],
			liked = row.liked == true,
			volume = old.volume,
			device = old.device,
			is_dj = is_dj,
			dj = if talks then data.WORDS[(place // 3) % #data.WORDS + 1] else nil,
		})
		write_position(0, false)
		write_queue()
		write_heard(row)
		write_lyrics()
	end)
	local function begin()
		if mine ~= starts then
			return
		end
		ui.batch(function()
			patch_player(({ waiting = false }))
			local p = B.player:peek()
			if p and p.dj ~= nil then
				local next_p: any = table.clone(p)
				next_p.dj = nil
				B.player:set(next_p)
			end
			local now = B.player:peek()
			write_position(0, now ~= nil and now.playing)
		end)
	end
	if talks then
		later(7000, begin)
	elseif starts % 4 == 0 then
		-- Now and then a song is slow to start.
		later(350, function()
			if mine == starts then
				patch_player({ waiting = true })
			end
		end)
		later(1500, begin)
	else
		later(180, begin)
	end
end

go = function(step: number)
	if #list == 0 then
		return
	end
	if step > 0 and #mine > 0 then
		start((table.remove(mine, 1) :: Added).row)
		return
	end
	local p = B.player:peek()
	for _ = 1, #list do
		if p and p.shuffling ~= "off" and step > 0 then
			place = (place * 31 + 7) % #list + 1
		else
			place = (place - 1 + step) % #list + 1
		end
		if list[place].playable ~= false then
			break
		end
	end
	start(list[place])
end

-- DJ takes a moment to pick. Until then the old song is there, or one that
-- stands for DJ.
local function ask_dj()
	starts += 1
	local mine = starts
	local old: any = B.player:peek()
	local next_p: any = table.clone(old or NOBODY)
	if not next_p.is_dj then
		wish = { shuffling = next_p.shuffling, smart = next_p.smart, ["repeat"] = next_p["repeat"] }
	end
	if old == nil then
		local stand_in = { uri = context, name = "DJ", artists = "", duration_ms = 0, liked = false, waiting = false }
		next_p = clone(next_p, stand_in)
	end
	next_p = clone(next_p, { is_dj = true, dj_asked = true, playing = true, shuffling = "off", smart = false, ["repeat"] = "off" })
	next_p.dj = nil
	ui.batch(function()
		B.player:set(next_p)
		write_position(if old then here() else 0, false)
	end)
	later(900, function()
		if mine == starts then
			start(list[place])
		end
	end)
end

local function play_from(index: number)
	local page = B.page:peek()
	context = if page then page.uri else nil
	list = view
	place = index
	if source and source.dj then
		ask_dj()
	else
		start(view[index])
	end
end

local function relike(state: any, uri: string, on: boolean)
	local out = table.clone(state:peek() or {})
	for i, one in out do
		if one.uri == uri then
			out[i] = clone(one, { liked = on })
		end
	end
	state:set(out)
end

local function set_liked(uri: string, on: boolean)
	ui.batch(function()
		relike(B.queue, uri, on)
		relike(B.heard, uri, on)
		for i, row in all do
			if row.uri == uri then
				all[i] = clone(row, { liked = on })
			end
		end
		for i, row in view do
			if row.uri == uri then
				view[i] = clone(row, { liked = on })
				local live = (B.rows:peek() :: any)[i]
				if live and live.loaded then
					B.rows:set_key(i, view[i])
				end
			end
		end
		local p = B.player:peek()
		if p and p.uri == uri then
			patch_player({ liked = on })
		end
	end)
end

local signing = 0

local songs_by_uri: { [string]: B.Row } = {}
local seen: { [any]: boolean } = {}

-- A song by its uri, wherever it was shown.
local function song(uri: string): B.Row
	local found = B.search:peek()
	for _, rows in { all, list, if found then found.songs else {} } :: { { B.Row } } do
		if not seen[rows] then
			seen[rows] = true
			for _, row in rows do
				if row.uri then
					songs_by_uri[row.uri] = row
				end
			end
		end
	end
	return songs_by_uri[uri] or data.songs(#uri * 31, 1)[1]
end

-- The open playlist's songs changed: the same list again, put together anew.
local function rearrange()
	for i, row in all do
		all[i] = clone(row, { position = i - 1 })
	end
	view = arrange(B.page:peek() :: B.Page)
	round += 1
	ui.batch(function()
		patch_page({ total = #all, duration_ms = length(all) })
		show(function()
			return true
		end)
	end)
end

-- Takes rows out of the open page, and gives them in its order.
local function take(ids: { string }): { B.Row }
	local out: { B.Row }, stay: { B.Row } = {}, {}
	for _, row in all do
		table.insert(if table.find(ids, row.id) then out else stay, row)
	end
	table.clear(all)
	table.move(stay, 1, #stay, 1, all)
	return out
end

-- Puts rows before another, or at the end.
local function put(into: { B.Row }, rows: { B.Row }, before: string?)
	local at = #into + 1
	for i, row in into do
		if row.id == before then
			at = i
			break
		end
	end
	for i, row in rows do
		table.insert(into, at + i - 1, row)
	end
end

local function set_playlist(uri: string, changes: any)
	for i, item in data.playlists do
		if item.uri == uri then
			data.playlists[i] = clone(item :: any, changes) :: any
		end
	end
	B.playlists:set(table.clone(data.playlists))
end

local function use_device(id: string)
	for i, one in world.devices do
		world.devices[i] = clone(one :: any, { active = one.id == id }) :: any
		if one.id == id then
			local p = B.player:peek()
			if p then
				local changed: any = table.clone(p)
				changed.device = if one.here then nil else one.name
				B.player:set(changed)
			end
		end
	end
	if B.devices:peek() then
		B.devices:set(table.clone(world.devices))
	end
end

local made = 0
local asked_for = 0

local ANSWERS: { [string]: (arg: any) -> () } = {
	open = function(arg)
		if arg.uri:find("^spotify:prerelease:") then
			places.upcoming(arg.uri)
			return
		end
		open(arg.uri)
		-- DJ's page plays as it opens.
		local p = B.player:peek()
		if source and source.dj and not (p and p.is_dj) then
			play_from(1)
		end
	end,
	dj_next = function()
		place = (place + 2) // 3 * 3 + 1
		if place > #list then
			place = 1
		end
		ask_dj()
	end,
	retry_page = again,
	refresh_page = again,
	rows_shown = function(arg)
		shown(arg.first, arg.last)
	end,
	play_row = function(arg)
		for i, row in view do
			if row.id == arg.id then
				play_from(i)
				return
			end
		end
	end,
	play_page = function(arg)
		if #view == 0 then
			return
		end
		if arg.shuffle ~= nil then
			patch_player({ shuffling = if arg.shuffle then "on" else "off" })
		end
		play_from(if arg.shuffle then data.dice(#view + starts)(#view) else 1)
	end,
	toggle = function()
		local p = B.player:peek()
		if p then
			ui.batch(function()
				patch_player({ playing = not p.playing })
				if p.dj == nil and not p.dj_asked then
					write_position(here(), not p.playing)
				end
			end)
		end
	end,
	next = function()
		go(1)
	end,
	previous = function()
		if here() > 3000 then
			write_position(0, running)
		else
			go(-1)
		end
	end,
	seek = function(arg)
		write_position(arg.ms, running)
	end,
	volume = function(arg)
		patch_player({ volume = arg.value })
	end,
	reshuffled = function()
		write_queue()
	end,
	["repeat"] = function(arg)
		patch_player({ ["repeat"] = arg.mode })
	end,
	like = function(arg)
		for _, uri in arg.uris or { arg.uri } do
			set_liked(uri, arg.on)
		end
	end,
	save_page = function(arg)
		world.save(arg.uri, arg.on)
		local page = B.page:peek()
		if page and page.uri == arg.uri then
			patch_page({ saved = arg.on })
		end
		notice(if arg.on then "Added to Your Library" else "Removed from Your Library", "info")
	end,
	queue_add = function(arg)
		added += 1
		table.insert(mine, { id = `q-{added}`, row = song(arg.uri) })
		write_queue()
		notice("Added to the queue", "info")
	end,
	-- The songs before it are passed over.
	queue_play = function(arg)
		for i, one in mine do
			if one.id == arg.id then
				table.move(mine, i + 1, #mine + i, 1)
				start(one.row)
				return
			end
		end
		local index = tonumber(arg.id:match("^n%-(%d+)$"))
		if index and list[index] then
			place = index
			start(list[index])
		end
	end,
	queue_remove = function(arg)
		for i, one in mine do
			if one.id == arg.id then
				table.remove(mine, i)
				write_queue()
				return
			end
		end
	end,
	queue_clear = function()
		table.clear(mine)
		write_queue()
	end,
	library_shown = function(arg)
		local now: any = B.library:peek()
		if now and now[arg.kind] then
			return
		end
		later(700, function()
			local out: any = table.clone(B.library:peek() or {})
			-- Podcasts fail the first time, to show how that looks.
			if arg.kind == "shows" and not (out.failed and out.failed.shows) and ui.args[1] == "broken" then
				out.failed = { shows = true }
			else
				out[arg.kind], out.failed = world.library[arg.kind], nil
			end
			B.library:set(out)
		end)
	end,
	copy_link = function()
		notice("Link copied", "info")
	end,
	filter = function(arg)
		round += 1
		asked = {}
		patch_page({ filter = arg.text })
		view = arrange(B.page:peek() :: B.Page)
		ui.batch(function()
			patch_page({ total = #view })
			show(function()
				return true
			end)
		end)
	end,
	sort = function(arg)
		round += 1
		asked = {}
		ui.batch(function()
			patch_page({ sort = arg.by, descending = arg.descending })
			view = arrange(B.page:peek() :: B.Page)
			show(function()
				return true
			end)
		end)
	end,
	chip = function(arg)
		local chips = B.chips:peek()
		local from = source
		if chips == nil or from == nil then
			return
		end
		local clearing = chips.selected == arg.id
		B.chips:set({ kind = chips.kind, items = chips.items, selected = if clearing then nil else chips.selected, pending = arg.id })
		round += 1
		local mine = round
		later(1000, function()
			if mine ~= round then
				return
			end
			local seed = from.seed
			local count = from.count
			if not clearing then
				for i, item in chips.items do
					if item.id == arg.id then
						seed = from.seed * 100 + i
						count = if chips.kind == "filter" then 40 + i * 23 else from.count
					end
				end
			end
			round += 1
			asked = {}
			all = songs(from, seed, count)
			ui.batch(function()
				view = arrange(B.page:peek() :: B.Page)
				patch_page({ total = #view, duration_ms = length(all) })
				B.chips:set({ kind = chips.kind, items = chips.items, selected = if clearing then nil else arg.id })
				show(function()
					return true
				end)
			end)
		end)
	end,
	go = function(arg)
		local to = spot + arg.by
		if trail[to] then
			spot = to
			ui.batch(function()
				show_page(trail[to])
			end)
		end
	end,
	home_shown = function()
		local now = B.home:peek()
		if now and not now.loading and now.error == nil then
			return
		end
		B.home:set({ greeting = "Good evening", recent = {}, shelves = {}, loading = true })
		later(700, function()
			local home = world.home()
			B.home:set({ greeting = "Good evening", recent = home.recent, shelves = home.shelves, loading = false })
		end)
	end,
	search = function(arg)
		asked_for += 1
		local mine = asked_for
		if arg.text:match("^%s*$") then
			B.search:set(nil)
			return
		end
		local old = B.search:peek()
		local waits: any = if old then table.clone(old) else world.search("\1")
		waits.text, waits.loading, waits.error = arg.text, true, nil
		B.search:set(waits)
		later(380, function()
			if mine ~= asked_for then
				return
			end
			local found = world.search(arg.text)
			if arg.text == "offline" then
				found.error = "Spotify did not answer in time."
			end
			B.search:set(found)
		end)
	end,
	play_songs = function(arg)
		local rows = {}
		for i, uri in arg.uris do
			rows[i] = song(uri)
		end
		context, list, place = nil, rows, 1
		start(list[1])
	end,
	play_song = function(arg)
		context, list, place = nil, { song(arg.uri) }, 1
		start(list[1])
	end,
	play_uri = function(arg)
		local from = world.source(arg.uri)
		if from then
			from.rows = from.rows or songs(from, from.seed, from.count)
			context, list, place = arg.uri, from.rows :: { B.Row }, 1
			if #list > 0 then
				start(list[1])
			end
		end
	end,
	radio = function(arg)
		context, list, place = nil, data.songs(#arg.uri * 13, 50), 1
		start(list[1])
		notice("Playing a radio of similar songs", "info")
	end,
	follow = function(arg)
		world.save(arg.uri, arg.on)
		local artist = B.artist:peek()
		if artist and artist.uri == arg.uri then
			B.artist:set(clone(artist :: any, { following = arg.on }) :: any)
			patch_page({ saved = arg.on })
		end
	end,
	-- All above where it lands is the listener's from then on.
	queue_move = function(arg)
		local order = table.clone(B.queue:peek())
		local from, last = nil :: number?, 0
		for i, one in order do
			if one.id == arg.id then
				from = i
			end
		end
		local moved = if from then table.remove(order, from) else nil
		if not moved then
			return
		end
		local to = #order + 1
		for i, one in order do
			if one.id == arg.before then
				to = i
			end
		end
		table.insert(order, to, moved)
		last = to
		for i, one in order do
			if one.queued then
				last = math.max(last, i)
			end
		end
		local rows: { [string]: B.Row } = {}
		for _, one in mine do
			rows[one.id] = one.row
		end
		table.clear(mine)
		for i = 1, last do
			local id = order[i].id
			local index = tonumber(id:match("^n%-(%d+)$"))
			if index and not rows[id] then
				taken[index] = true
			end
			table.insert(mine, { id = id, row = rows[id] or list[index :: number] })
		end
		write_queue()
	end,
	lyrics_shown = function(arg)
		words_shown = arg.on
		local p, words = B.player:peek(), B.lyrics:peek()
		if arg.on and p and not (words and words.uri == p.uri and words.status == "ready") then
			write_lyrics()
		end
	end,
	lyrics_retry = write_lyrics,
	devices_shown = function(arg)
		if arg.on then
			later(if B.devices:peek() then 0 else 600, function()
				B.devices:set(table.clone(world.devices))
			end)
		end
	end,
	use_device = function(arg)
		use_device(arg.id)
	end,
	playlist_new = function(arg)
		made += 1
		local uri = `spotify:playlist:new{made}`
		local rows = {}
		for i, one in arg.uris or {} do
			rows[i] = clone(song(one), { id = `new{made}-{i}`, position = i - 1, added = "Today" })
		end
		data.sources[uri] = {
			seed = 1,
			count = #rows,
			rows = rows,
			page = {
				uri = uri,
				kind = "playlist",
				title = arg.name,
				owner = "Robin",
				owner_image = data.cover(9),
				total = #rows,
				loading = true,
				can_edit = true,
				mine = true,
				public = arg.public == true,
				kind_label = if arg.public then "Public Playlist" else "Private Playlist",
				filter = "",
				sort = "custom",
				descending = false,
			},
		}
		table.insert(data.playlists, 1, { id = uri, uri = uri, name = arg.name, owner = "Robin", mine = true, can_edit = true, depth = 0, folder = false })
		B.playlists:set(table.clone(data.playlists))
		open(uri)
	end,
	playlist_edit = function(arg)
		local from = data.sources[arg.uri]
		if from then
			from.page.title = arg.name or from.page.title
			from.page.description = arg.description or from.page.description
			set_playlist(arg.uri, { name = from.page.title })
			local page = B.page:peek()
			if page and page.uri == arg.uri then
				patch_page({ title = from.page.title, description = from.page.description })
			end
		end
	end,
	playlist_add = function(arg)
		local from = data.sources[arg.uri]
		if from == nil then
			return
		end
		local rows = from.rows or songs(from, from.seed, from.count)
		from.rows = rows
		local new = {}
		for i, uri in arg.uris do
			added += 1
			new[i] = clone(song(uri), { id = `add-{added}`, position = #rows + i - 1, added = "Today" })
		end
		put(rows, new, arg.before)
		from.count = #rows
		from.page.total = #rows
		notice(`Added to {from.page.title}`, "info")
		local page = B.page:peek()
		if page and page.uri == arg.uri then
			all = rows
			rearrange()
		end
	end,
	playlist_remove = function(arg)
		take(arg.ids or { arg.id })
		rearrange()
	end,
	playlist_move = function(arg)
		local ids: { string } = arg.ids or { arg.id }
		-- Before one of themselves is before the next that stays.
		local before: string? = arg.before
		if before and table.find(ids, before) then
			local at = 1
			while all[at] and all[at].id ~= before do
				at += 1
			end
			while all[at] and table.find(ids, all[at].id) do
				at += 1
			end
			before = if all[at] then all[at].id else nil
		end
		put(all, take(ids), before)
		rearrange()
	end,
	playlist_delete = function(arg)
		for i, item in data.playlists do
			if item.uri == arg.uri then
				table.remove(data.playlists, i)
				break
			end
		end
		data.sources[arg.uri] = nil
		B.playlists:set(table.clone(data.playlists))
		local page = B.page:peek()
		if page and page.uri == arg.uri then
			open(B.HOME)
		end
		notice("Playlist deleted", "info")
	end,
	sign_in = function(arg)
		signing += 1
		local mine = signing
		local id = arg.client_id or "0123456789abcdef0123456789abcdef"
		B.session:set({ status = "signing_in", client_id = id, message = "Sign in with Spotify in your browser, then come back here." })
		later(2400, function()
			if mine ~= signing then
				return
			end
			-- An ID of one repeated digit goes wrong, to show how that looks.
			if id == string.rep("0", 32) then
				B.session:set({ status = "signed_out", client_id = id, problem = "client_id", message = "Spotify does not know this Client ID. Copy it again from the dashboard." })
				return
			elseif id == string.rep("f", 32) then
				B.session:set({ status = "failed", client_id = id, message = "Spotify did not answer. Check your internet connection, then try again." })
				return
			end
			B.session:set({ status = "connecting", client_id = id })
			later(1400, function()
				if mine == signing then
					M.sign_in(id)
				end
			end)
		end)
	end,
	cancel_sign_in = function()
		signing += 1
		B.session:set({ status = "signed_out", client_id = B.session:peek().client_id })
	end,
	sign_out = function()
		signing += 1
		starts += 1
		if ending then
			ending()
			ending = nil
		end
		ui.batch(function()
			B.player:set(nil)
			B.nav:set(nil)
			B.home:set(nil)
			B.search:set(nil)
			B.friends:set(nil)
			trail, spot = {}, 0
			B.queue:set({})
			B.page:set(nil)
			B.library:set(nil)
			B.session:set({ status = "signed_out", client_id = "0123456789abcdef0123456789abcdef" })
		end)
	end,
}

require("./account")(ANSWERS, { later = later, notice = notice, open = open, songs = songs_by_uri })
require("./quick")(ANSWERS, {
	queued = mine,
	write_queue = write_queue,
	song = song,
	songs = function(from)
		from.rows = from.rows or songs(from, from.seed, from.count)
		return from.rows :: { B.Row }
	end,
	later = later,
	notice = notice,
	patch_page = patch_page,
	rearrange = rearrange,
	set_playlist = set_playlist,
})
places.join(ANSWERS, later, {
	play = function(uri, rows, at)
		context, list, place = uri, rows, at
		start(rows[at])
	end,
	rows = function()
		return all
	end,
})
players.hook(ANSWERS, later)

function M.sign_in(id: string?)
	ui.batch(function()
		B.playlists:set(table.clone(data.playlists))
		B.friends:set(world.friends())
		B.session:set({ status = "ready", name = "Robin", image = data.cover(9), client_id = id })
	end)
end

-- What `demo.luau <name>` opens, beside the playlists by their keys.
local PLACES: { [string]: string } = {
	search = B.SEARCH,
	album = "spotify:album:demo7x5",
	artist = "spotify:artist:demo3",
	show = "spotify:show:demo1",
	liked = B.LIKED,
	files = B.LOCAL,
	files_new = B.LOCAL,
	files_refused = B.LOCAL,
}

-- These take rows of the open page in place of songs.
local TAKES = { like = true, play_songs = true, queue_add = true, queue_next = true, playlist_add = true, add_shown = true }

local function named(ids: { string }): { string }
	local uris = {}
	for _, row in all do
		if row.uri and row.playable ~= false and table.find(ids, row.id) then
			table.insert(uris, row.uri)
		end
	end
	return uris
end

function M.start(first: string?)
	local of_background = background.answers(later)
	background.start(ui.args[2], ui.args[3], ui.args[4])
	B.answer_with(function(name, arg)
		local answer = ANSWERS[name] or of_background[name]
		if answer then
			if TAKES[name] and arg and arg.ids then
				arg = clone(arg, { uris = named(arg.ids) })
			end
			answer(arg)
		end
	end)
	for name, answer in settings.answers(later, notice) do
		ANSWERS[name] = answer
	end
	settings.start()
	local_files(ANSWERS, {
		later = later,
		notice = notice,
		fill = function(uri, rows)
			local from = data.sources[uri]
			from.rows, from.count, from.page.total = rows, #rows, #rows
			local page = B.page:peek()
			if page and page.uri == uri and not page.loading then
				all = rows
				rearrange()
			end
		end,
	}, first)
	if first == "signed_out" then
		B.session:set({ status = "signed_out" })
	else
		M.sign_in()
		open(B.HOME)
		if first ~= "home" then
			open(PLACES[first or ""] or places.NAMES[first or ""] or `spotify:playlist:{first or "dunes"}`)
		end
	end
end

return M
