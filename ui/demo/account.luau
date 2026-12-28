-- The demo's stand-in for the account: docs/bridge/account.md with invented
-- people and words. The host lends what it keeps the songs with.

local B = require("../bridge")
local data = require("./data")

type Answers = { [string]: (arg: any) -> () }
type Host = {
	later: (ms: number, run: () -> ()) -> () -> (),
	notice: (text: string, tone: "info" | "error") -> (),
	open: (uri: string) -> (),
	-- The songs by their uris, for `playlist_add`.
	songs: { [string]: B.Row },
}

local PEOPLE = { "Noor Haddad", "Ada Moreau", "Kwame Asante-Lindgren", "Ines Valadares", "Tomas Eklund" }
local IDEAS = {
	"Warm soul for a rainy Sunday",
	"Songs from the nineties I may have missed",
	"Slow piano to read by, without a single word sung",
	"Loud guitars for the last kilometre",
}
local WORDS = {
	"The part about the harbour bells stayed with me all week.",
	"I listened to this on the night train and missed my stop.",
	"Could you do one on lighthouses next? My grandfather kept one for thirty years, and nobody ever asks about the paperwork.",
	"Lovely pace. Nobody shouts.",
	"حلقة رائعة، شكراً لكم",
	"The guest is right about the tides, but the map in the notes shows the other bay.",
}

local function changed(value: any, changes: any): any
	local out = table.clone(value)
	for key, new in changes do
		out[key] = if new == "nil" then nil else new
	end
	return out
end

-- Something that looks like a QR code, and leads nowhere.
local function picture(): B.Qr
	local size = 29
	local roll = data.dice(41)
	local function dark(x: number, y: number): boolean
		for _, corner in { { 0, 0 }, { size - 7, 0 }, { 0, size - 7 } } do
			local cx, cy = x - corner[1], y - corner[2]
			if cx >= -1 and cx <= 7 and cy >= -1 and cy <= 7 then
				local ring = math.max(math.abs(cx - 3), math.abs(cy - 3))
				return ring == 3 or ring <= 1
			end
		end
		return roll(2) == 1
	end
	local runs = {}
	for y = 0, size - 1 do
		local from: number? = nil
		for x = 0, size do
			local on = x < size and dark(x, y)
			if on and not from then
				from = x
			elseif not on and from then
				table.insert(runs, { x = from, y = y, w = x - from })
				from = nil
			end
		end
	end
	return { size = size, runs = runs }
end

return function(answers: Answers, host: Host)
	local later, notice = host.later, host.notice
	local made = 0
	local function id(): string
		made += 1
		return tostring(made)
	end

	-- The account's lists --------------------------------------------------

	B.account:set {
		pins = { "spotify:playlist:focus", "folder:seasons" },
		hidden_artists = {},
		left_out = {},
		finished = {},
		folders = true,
		jam = true,
		prompted = true,
	}
	B.blend:set { pending = false }
	B.prompted:set { ideas = {}, making = false }

	local function mark(list: string): (arg: any) -> ()
		return function(arg)
			local account: any = B.account:peek()
			local uris: { string } = table.clone(account[list])
			local i = table.find(uris, arg.uri)
			if i then
				table.remove(uris, i)
			end
			if arg.on then
				-- A new pin goes under the others.
				table.insert(uris, if list == "pins" then #uris + 1 else 1, arg.uri)
			end
			B.account:set(changed(account, { [list] = uris }))
		end
	end
	answers.pin = mark("pins")
	answers.hide_artist = mark("hidden_artists")
	answers.leave_out = mark("left_out")
	answers.finish = mark("finished")

	-- Folders ---------------------------------------------------------------

	local side = data.playlists
	local function share()
		B.playlists:set(table.clone(side))
	end
	local function at(row: string): number?
		for i, item in side do
			if item.id == row then
				return i
			end
		end
		return nil
	end
	-- The last row of what lies in the folder at `i`, or the row itself.
	local function last(i: number): number
		local depth = side[i].depth
		if side[i].folder then
			while side[i + 1] and side[i + 1].depth > depth do
				i += 1
			end
		end
		return i
	end
	local function take(row: string): { B.Playlist }
		local i = at(row)
		local out = {}
		if i then
			for _ = i, last(i) do
				table.insert(out, table.remove(side, i) :: B.Playlist)
			end
		end
		return out
	end
	local function put(rows: { B.Playlist }, i: number, depth: number)
		local by = depth - (if rows[1] then rows[1].depth else 0)
		for k, row in rows do
			table.insert(side, i + k - 1, changed(row, { depth = row.depth + by }))
		end
	end
	answers.folder_new = function(arg)
		local rows = {}
		for _, row in arg.ids or {} do
			table.insert(rows, take(row))
		end
		local key = `folder:new{id()}`
		table.insert(side, 1, { id = key, uri = key, name = arg.name, depth = 0, folder = true } :: any)
		local i = 2
		for _, some in rows do
			put(some, i, 1)
			i += #some
		end
		share()
	end
	answers.folder_rename = function(arg)
		local i = at(arg.id)
		if i then
			side[i] = changed(side[i], { name = arg.name })
			share()
		end
	end
	answers.folder_delete = function(arg)
		local i = at(arg.id)
		if i then
			for k = i + 1, last(i) do
				side[k] = changed(side[k], { depth = side[k].depth - 1 })
			end
			table.remove(side, i)
			share()
		end
	end
	answers.sidebar_move = function(arg)
		local rows = take(arg.id)
		local before = if arg.before then at(arg.before) else nil
		local into = if arg.into then at(arg.into) else nil
		if before then
			put(rows, before, side[before].depth)
		elseif into then
			put(rows, last(into) + 1, side[into].depth + 1)
		else
			put(rows, #side + 1, 0)
		end
		share()
	end

	-- Public or not -----------------------------------------------------------

	for _, from in data.sources do
		if from.page.mine then
			from.page.public = from.page.title == "Deep focus"
			from.page.kind_label = if from.page.public then "Public Playlist" else "Private Playlist"
		end
	end
	local edit = answers.playlist_edit
	answers.playlist_edit = function(arg)
		edit(arg)
		local from = data.sources[arg.uri]
		if from and arg.public ~= nil then
			from.page.public = arg.public
			from.page.kind_label = if arg.public then "Public Playlist" else "Private Playlist"
			local page = B.page:peek()
			if page and page.uri == arg.uri then
				B.page:set(changed(page, { public = arg.public, kind_label = from.page.kind_label }))
			end
		end
	end

	-- What belongs to the open page --------------------------------------------

	local seeds = 900
	local prompts: { [string]: string } = { ["spotify:playlist:sunday"] = "Slow records for late on a Sunday, nothing too sad" }
	local stars: { [string]: number } = {}

	local function fresh(uri: string)
		seeds += 1
		local songs = data.songs(seeds, 10)
		for _, row in songs do
			host.songs[row.uri :: string] = row
		end
		later(700, function()
			local suggested = B.suggested:peek()
			if suggested and suggested.uri == uri then
				B.suggested:set { uri = uri, loading = false, songs = songs }
			end
		end)
	end
	local function rate(uri: string, pending: boolean)
		B.rating:set { uri = uri, average = 4.6, total = 18240, mine = stars[uri], can_rate = true, pending = pending }
	end

	local open: string? = nil
	ui.effect(function()
		local page: B.Page? = B.page:get()
		local uri = if page then page.uri else nil
		if uri == open then
			return
		end
		open = uri
		local list = page ~= nil and page.kind == "playlist"
		local mine = list and (page :: B.Page).mine == true
		B.suggested:set(nil)
		B.sharing:set(if mine then { uri = uri :: string, pending = false } else nil)
		if page and page.kind == "show" then
			rate(uri :: string, false)
		else
			B.rating:set(nil)
		end
		local prompt = prompts[uri or ""]
		B.prompted:set(changed(B.prompted:peek(), {
			error = "nil",
			open = if prompt then { uri = uri, prompt = prompt, summary = "Unhurried songs with room in them, mostly from the seventies.", pending = false } else "nil",
		}))
	end)

	answers.suggested_shown = function()
		local page = B.page:peek()
		if page and page.mine and page.kind == "playlist" and B.suggested:peek() == nil then
			B.suggested:set { uri = page.uri, loading = true, songs = {} }
			fresh(page.uri)
		end
	end
	answers.suggested_refresh = function()
		local suggested = B.suggested:peek()
		if suggested then
			B.suggested:set(changed(suggested, { loading = true }))
			fresh(suggested.uri)
		end
	end
	answers.suggested_add = function(arg)
		local suggested = B.suggested:peek()
		if not suggested then
			return
		end
		local songs = table.clone(suggested.songs)
		for i, row in songs do
			if row.uri == arg.uri then
				table.remove(songs, i)
				break
			end
		end
		B.suggested:set(changed(suggested, { songs = songs }))
		answers.playlist_add { uri = suggested.uri, uris = { arg.uri } }
	end

	-- Shuffle -------------------------------------------------------------------

	local chosen: { [string]: B.Shuffling } = {}
	local NEXT: { [string]: B.Shuffling } = { off = "on", on = "off", smart = "off" }
	local function offers(uri: string?): boolean
		return uri == B.LIKED or uri ~= nil and uri:find("^spotify:playlist:") ~= nil
	end
	local function mode(uri: string): B.Shuffling
		local p: B.Player? = B.player:get()
		if p and p.context == uri then
			return p.shuffling
		end
		return chosen[uri] or (if p and p.shuffling ~= "off" then "on" else "off")
	end
	local function about(uri: string): B.PageShuffle
		return { uri = uri, mode = mode(uri), smart = offers(uri) }
	end
	local function write()
		local page: B.Page?, place: B.Place? = B.page:get(), B.place:get()
		B.shuffling:set {
			page = if page and page.kind ~= "show" and not page.is_dj then about(page.uri) else nil,
			place = if place then about(place.uri) else nil,
		}
	end
	local function set_player(new: B.Shuffling)
		local p = B.player:peek() :: B.Player
		B.player:set(changed(p, { shuffling = new, smart = offers(p.context) }))
		answers.reshuffled()
		local out = {}
		for i, one in if new == "smart" then B.queue:peek() else {} do
			if i % 3 == 1 then
				table.insert(out, one.uri)
			end
		end
		B.mixed:set(out)
	end
	local from: string? = nil
	ui.effect(function()
		local p: B.Player? = B.player:get()
		if p and p.context ~= from then
			from = p.context
			set_player(chosen[p.context or ""] or p.shuffling)
		end
		write()
	end)
	answers.shuffle_step = function(arg)
		local p = B.player:peek()
		local uri = arg.uri or (if p then p.context else nil)
		if not uri then
			return
		end
		local old = mode(uri)
		local new = if old == "on" and offers(uri) then "smart" else NEXT[old]
		chosen[uri] = new
		if p and p.context == uri then
			set_player(new)
		end
		write()
	end

	-- Links ---------------------------------------------------------------------

	answers.playlist_invite = function()
		local uri = open :: string
		B.sharing:set { uri = uri, pending = true }
		later(700, function()
			if uri == open then
				B.sharing:set { uri = uri, pending = false, link = `https://open.spotify.com/playlist/demo?pt=invented{id()}` }
				notice("Link copied", "info")
			end
		end)
	end
	answers.playlist_join = function()
		later(700, function()
			host.open("spotify:playlist:long")
		end)
	end
	answers.blend_invite = function()
		B.blend:set { pending = true }
		later(700, function()
			B.blend:set { pending = false, link = `https://open.spotify.com/blend/invitation/invented{id()}` }
			notice("Link copied", "info")
		end)
	end
	answers.blend_look = function(arg)
		if arg.link == "" then
			B.blend:set(changed(B.blend:peek(), { invitation = "nil", pending = false }))
			return
		end
		B.blend:set { pending = true }
		later(700, function()
			B.blend:set {
				pending = false,
				invitation = {
					title = "Blend with Noor",
					subtitle = "One playlist of what you both like, new every day.",
					button = "Join Blend",
					people = { { name = PEOPLE[1], image = data.cover(20) }, { name = "Robin", image = data.cover(9) } },
					can_join = true,
				},
			}
		end)
	end
	answers.blend_join = function()
		B.blend:set(changed(B.blend:peek(), { pending = true }))
		later(900, function()
			B.blend:set { pending = false }
			host.open("spotify:playlist:coast")
		end)
	end

	-- A Jam ------------------------------------------------------------------------

	-- Goes up as one begins or ends: people come to no other.
	local jams = 0
	local function patch(changes: any)
		local jam = B.jam:peek()
		if jam then
			B.jam:set(changed(jam, changes))
		end
	end
	local function comes(i: number, is_host: boolean?)
		local jam = B.jam:peek()
		if jam then
			local people = table.clone(jam.people)
			table.insert(people, { id = tostring(i), name = PEOPLE[i], image = if i % 2 == 1 then data.cover(19 + i) else nil, me = false, host = is_host == true })
			patch { people = people }
		end
	end
	local me: B.Guest = { id = "me", name = "Robin", image = data.cover(9), me = true, host = true }
	answers.jam_start = function()
		jams += 1
		local now = jams
		B.jam:set { host = true, pending = true, people = {}, here = true, can_remove = false }
		later(900, function()
			if now ~= jams then
				return
			end
			B.jam:set {
				host = true,
				pending = false,
				people = { me },
				link = "https://open.spotify.com/socialsession/invented",
				qr = picture(),
				here = true,
				queue_only = false,
				guest_volume = true,
				can_remove = true,
			}
			for i, after in { 2500, 4000, 6500 } do
				later(after, function()
					if now == jams then
						comes(i)
					end
				end)
			end
		end)
	end
	answers.jam_join = function()
		jams += 1
		local now = jams
		B.jam:set { host = false, pending = true, people = {}, here = false, can_remove = false }
		later(900, function()
			if now == jams then
				B.jam:set { host = false, pending = false, people = { changed(me, { host = false }) }, device = "Kitchen speaker", here = false, can_remove = false }
				comes(1, true)
				comes(2)
			end
		end)
	end
	answers.jam_leave = function()
		jams += 1
		B.jam:set(nil)
	end
	answers.jam_remove = function(arg)
		local jam = B.jam:peek()
		if jam then
			local people = {}
			for _, person in jam.people do
				if person.id ~= arg.id then
					table.insert(people, person)
				end
			end
			patch { people = people }
		end
	end
	answers.jam_queue_only = function(arg)
		patch { queue_only = arg.on }
	end
	answers.jam_guest_volume = function(arg)
		patch { guest_volume = arg.on }
	end
	answers.jam_copy = function()
		notice("Link copied", "info")
	end

	-- Podcasts -----------------------------------------------------------------------

	answers.rate = function(arg)
		local uri = open :: string
		stars[uri] = arg.stars
		rate(uri, true)
		later(500, function()
			if uri == open then
				rate(uri, false)
			end
		end)
	end

	local function comment(i: number, changes: any?): B.Comment
		return changed({
			id = `c{i}`,
			text = WORDS[(i - 1) % #WORDS + 1],
			name = PEOPLE[(i - 1) % #PEOPLE + 1],
			image = if i % 3 == 0 then nil else data.cover(i + 3),
			at = os.time() * 1000 - i * i * 5400000,
			mine = false,
			pinned = i == 1,
			waiting = false,
			sensitive = i == 6,
			likes = (i * 37) % 90,
			replies = if i % 4 == 2 then 2 else 0,
		}, changes or {})
	end
	local function talk(changes: any)
		local comments = B.comments:peek()
		if comments then
			B.comments:set(changed(comments, changes))
		end
	end
	answers.comments_shown = function(arg)
		local uri = if arg then arg.uri else nil
		if not uri then
			B.comments:set(nil)
			return
		end
		B.comments:set { uri = uri, loading = true, total = 0, items = {}, more = false, can_comment = true, can_reply = true, sending = false }
		later(600, function()
			local now = B.comments:peek()
			if now and now.uri == uri then
				local items = {}
				for i = 1, 12 do
					items[i] = comment(i)
				end
				talk { loading = false, total = 36, items = items, more = true }
			end
		end)
	end
	answers.comments_more = function()
		talk { loading = true }
		later(600, function()
			local now = B.comments:peek()
			if now then
				local items = table.clone(now.items)
				for i = #items + 1, math.min(#items + 12, 36) do
					items[i] = comment(i)
				end
				talk { loading = false, items = items, more = #items < 36 }
			end
		end)
	end
	local function each_said(run: (said: B.Comment) -> B.Comment?)
		local now = B.comments:peek()
		if now then
			local items = {}
			for _, said in now.items do
				local new = run(said)
				if new and new.answers then
					local below = {}
					for _, answer in new.answers do
						table.insert(below, run(answer))
					end
					new = changed(new, { answers = below })
				end
				table.insert(items, new)
			end
			talk { items = items }
		end
	end
	answers.comment_replies = function(arg)
		later(500, function()
			each_said(function(said)
				return if said.id == arg.id
					then changed(said, { answers = { comment(3, { id = `{arg.id}-1`, replies = "nil" }), comment(4, { id = `{arg.id}-2`, replies = "nil" }) } })
					else said
			end)
		end)
	end
	answers.comment_add = function(arg)
		local new = comment(1, { id = `mine{id()}`, text = arg.text, name = "Robin", image = data.cover(9), at = os.time() * 1000, mine = true, pinned = false, pending = true, waiting = true, likes = 0, replies = 0 })
		local now = B.comments:peek()
		if not now then
			return
		end
		if arg.to then
			each_said(function(said)
				if said.id ~= arg.to then
					return said
				end
				local below = table.clone(said.answers or {})
				table.insert(below, changed(new, { replies = "nil" }))
				return changed(said, { answers = below, replies = #below })
			end)
		else
			local items = table.clone(now.items)
			table.insert(items, 1, new)
			talk { items = items, total = now.total + 1 }
		end
		talk { sending = true }
		later(700, function()
			talk { sending = false }
			each_said(function(said)
				return if said.id == new.id then changed(said, { pending = "nil" }) else said
			end)
		end)
	end
	answers.comment_delete = function(arg)
		each_said(function(said)
			return if said.id == arg.id then nil else said
		end)
	end

	-- From words ------------------------------------------------------------------------

	answers.prompted_shown = function()
		later(400, function()
			local ideas = {}
			for i, text in IDEAS do
				ideas[i] = { id = tostring(i), text = text }
			end
			B.prompted:set(changed(B.prompted:peek(), { ideas = ideas, error = "nil" }))
		end)
	end
	answers.prompted_make = function(arg)
		B.prompted:set(changed(B.prompted:peek(), { making = true, error = "nil" }))
		later(3000, function()
			-- Words of one letter go wrong, to show how that looks.
			if #arg.text == 1 then
				B.prompted:set(changed(B.prompted:peek(), { making = false, error = "Say a little more about what you want to hear." }))
				return
			end
			B.prompted:set(changed(B.prompted:peek(), { making = false }))
			local uris = {}
			for i, row in data.songs(#arg.text + 700, 30) do
				host.songs[row.uri :: string] = row
				uris[i] = row.uri :: string
			end
			answers.playlist_new { name = arg.text, uris = uris }
			local page = B.page:peek()
			if page then
				prompts[page.uri] = arg.text
				open = nil
				B.page:set(table.clone(page))
			end
		end)
	end
	local function again(text: string?)
		local prompted = B.prompted:peek()
		local now = if prompted then prompted.open else nil
		if now then
			local uri = now.uri
			prompts[uri] = text or now.prompt
			local new = changed(now, { prompt = prompts[uri], pending = true })
			B.prompted:set(changed(prompted, { open = new }))
			later(2500, function()
				if uri == open then
					B.prompted:set(changed(B.prompted:peek(), { open = changed(new, { pending = false }) }))
				end
			end)
		end
	end
	answers.prompted_edit = function(arg)
		again(arg.text)
	end
	answers.prompted_refresh = function()
		again()
	end
end
