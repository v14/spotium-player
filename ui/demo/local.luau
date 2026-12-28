-- The demo's stand-in for docs/bridge/local.md: a folder of music, files in
-- the account, and files on their way there. Nothing leaves the demo.

local B = require("../bridge")
local data = require("./data")

type Answers = { [string]: (arg: any) -> () }
type Host = {
	later: (ms: number, run: () -> ()) -> () -> (),
	notice: (text: string, tone: "info" | "error") -> (),
	-- Shows these songs on the page of an address, if it is open.
	fill: (uri: string, rows: { B.Row }) -> (),
}

local OWN = {
	{ "Rehearsal tape, side A", "Robin", "Rehearsals" },
	{ "Kitchen demo", "Robin, Ada Moreau", "Rehearsals" },
	{ "Grandmother sings in the garden", "Family", "Tapes from the attic" },
	{ "Harbour at five in the morning", "Field notes", "Places" },
	{ "The long version nobody wanted, with the false start and the dog left in", "Low Harbour", "Live at the Boathouse" },
	{ "Night train, window seat", "Field notes", "Places" },
	{ "Waltz for the landlady", "Oskar Lindqvist Trio", "Live at the Boathouse" },
	{ "Untitled 4", "Unknown Artist", "Unknown Album" },
}
local PEOPLE = { "Noor Haddad", "Kwame Asante-Lindgren", "Ines Valadares" }
local HOUR = 3600000
local MONTHS = { "Nov", "Oct", "Sep", "Aug", "Jul", "Jun", "May", "Apr", "Mar", "Feb", "Jan" }

-- When the song at this place was added, newest first.
local function since(i: number): string
	if i <= 5 then
		return if i <= 2 then "Today" else "Yesterday"
	elseif i <= 8 then
		return `{i - 3} days ago`
	end
	return `{27 - (i - 9) % 3 * 9} {MONTHS[(i - 9) // 3 + 1]} 2026`
end

return function(answers: Answers, host: Host, first: string?)
	local later = host.later
	local all: { B.Row } = {}
	local made = 0
	-- The first way to show it: with everything, without a folder, or in a
	-- country that has no importing.
	local bare, refused = first == "files_new", first == "files_refused"

	local function change(changes: any)
		local out: any = table.clone(B.local_files:peek() :: any)
		for key, value in changes do
			out[key] = if value == "nil" then nil else value
		end
		B.local_files:set(out)
	end

	local function song(i: number): B.Row
		local of = OWN[(i - 1) % #OWN + 1]
		local row = data.songs(500 + i, 1)[1]
		local again = (i - 1) // #OWN
		row.id = `file-{i}`
		row.name = if again == 0 then of[1] else `{of[1]} ({again + 1})`
		row.artists, row.album = of[2], of[3]
		row.artist_uri, row.album_uri, row.by, row.liked, row.explicit, row.playable = nil, nil, nil, nil, nil, true
		row.image = if i % 5 == 4 then nil else data.cover(i * 5)
		row.mac = refused or i % 6 ~= 2
		row.account = not refused and (i % 6 == 2 or i % 6 == 5)
		row.uri = if row.mac then `spotify:local:demo:files:{i}:200` else `spotify:episode:file{i}`
		data.age[row.id] = i
		return row
	end

	-- Puts the songs that the page shows on it, and counts them.
	local function lay()
		local now = B.local_files:peek() :: B.Local
		local rows, files, imported = {}, 0, 0
		for _, row in all do
			files += if row.mac then 1 else 0
			imported += if row.account then 1 else 0
			if now.only == "all" or (now.only == "mac" and row.mac) or (now.only == "account" and row.account) then
				local one = table.clone(row)
				one.position = #rows
				table.insert(rows, one)
			end
		end
		change { files = files, imported = imported, here = #all > 0 }
		host.fill(B.LOCAL, rows)
	end

	local function fill(count: number)
		for i = 1, count do
			table.insert(all, song(i))
		end
		-- One is still being got ready.
		if not refused then
			local fresh = song(count + 1)
			fresh.name, fresh.artists, fresh.album = "Boathouse encore", "Low Harbour", nil
			fresh.mac, fresh.account, fresh.playable, fresh.uri = false, true, false, "spotify:episode:fresh"
			table.insert(all, 1, fresh)
		end
		for i, row in all do
			data.age[row.id], row.added = i, since(i)
		end
	end

	B.local_files:set {
		folder = if bare then nil else "/Users/robin/Music/Own",
		reading = false,
		here = false,
		files = 0,
		imported = 0,
		skipped = if bare then 0 else 2,
		only = "all",
		hours = if refused then nil else { used = 3, total = 100 },
		refused = if refused then "Spotify doesn't offer importing files to this account yet" else nil,
		importing = if bare or refused
			then {}
			else {
				{ id = "i1", title = "Boathouse, second set", status = "sending", share = 0.42 },
				{ id = "i2", title = "Letters from the lake, read aloud", status = "processing", share = 1 },
				{ id = "i3", title = "Attic tape 9", status = "failed", share = 0, error = "Spotify could not be reached.", again = true },
			},
	}
	data.sources[B.LOCAL] = {
		seed = 1,
		count = 0,
		rows = all,
		page = {
			uri = B.LOCAL,
			kind = "local",
			title = "Local Files",
			owner = "Robin",
			owner_image = data.cover(9),
			total = 0,
			loading = true,
			filter = "",
			sort = "added",
			descending = true,
		},
	}
	if not bare then
		fill(if refused then 5 else 34)
	end
	lay()

	local folder = answers.local_files
	answers.local_files = function(arg)
		if folder then
			folder(arg)
		end
		if not arg.on then
			local stay = {}
			for _, row in all do
				if row.account then
					row.mac = false
					table.insert(stay, row)
				end
			end
			all = stay
			change { folder = "nil", skipped = 0 }
			lay()
			return
		end
		change { folder = "/Users/robin/Music", reading = #all == 0 }
		later(900, function()
			if #all == 0 then
				fill(20)
			end
			change { reading = false }
			lay()
		end)
	end
	answers.local_refresh = function()
		host.notice("Local Files is up to date", "info")
	end
	answers.local_only = function(arg)
		change { only = arg.only }
		lay()
	end

	-- Importing ---------------------------------------------------------------

	answers.local_pick = function(arg)
		change { picked = { reading = true, files = {}, left_ms = 97 * HOUR } }
		later(700, function()
			local files, over = {}, 0
			for i, path in arg.paths do
				if i > 10 then
					over += 1
				else
					local name = path:match("([^/]+)%.%w+$") or path
					files[i] = {
						id = `p{i}`,
						title = name,
						artists = if i % 3 == 0 then nil else "Robin",
						image = if i % 3 == 0 then nil else data.cover(i * 7),
						duration_ms = (150 + i * 37) * 1000,
					}
				end
			end
			change {
				picked = {
					reading = false,
					files = files,
					left_out = if over > 0 then "Only 10 files can go at once" else nil,
					left_ms = 97 * HOUR,
				},
			}
		end)
	end
	answers.local_pick_close = function()
		change { picked = "nil" }
	end
	local function move(id: string, changes: any)
		local list = table.clone((B.local_files:peek() :: B.Local).importing)
		for i, one in list do
			if one.id == id then
				local new: any = table.clone(one)
				for key, value in changes do
					new[key] = if value == "nil" then nil else value
				end
				list[i] = new
			end
		end
		change { importing = list }
	end
	local function away(id: string)
		local list = {}
		for _, one in (B.local_files:peek() :: B.Local).importing do
			if one.id ~= id then
				table.insert(list, one)
			end
		end
		change { importing = list }
	end
	local function send(id: string)
		move(id, { status = "sending", error = "nil", again = "nil", share = 0 })
		for step = 1, 10 do
			later(step * 260, function()
				move(id, if step < 10 then { share = step / 10 } else { status = "processing", share = 1 })
			end)
		end
		later(6000, function()
			away(id)
		end)
	end
	answers.local_import = function(arg)
		local list = table.clone((B.local_files:peek() :: B.Local).importing)
		for _, file in arg.files do
			made += 1
			table.insert(list, { id = `n{made}`, title = file.title, status = "waiting" :: any, share = 0 })
			local id = `n{made}`
			later(400 * made, function()
				send(id)
			end)
		end
		change { picked = "nil", importing = list }
	end
	answers.local_stop = function(arg)
		away(arg.id)
	end
	answers.local_forget = answers.local_stop
	answers.local_again = function(arg)
		send(arg.id)
	end
	answers.local_remove = function(arg)
		for i, row in all do
			if row.uri == arg.uri then
				if row.mac then
					row.account = false
				else
					table.remove(all, i)
				end
				break
			end
		end
		lay()
		host.notice("Removed from your account", "info")
	end

	-- Sharing -----------------------------------------------------------------

	answers.local_share = function()
		later(400, function()
			host.notice("Link copied. It works for a week", "info")
		end)
	end
	answers.local_people = function(arg)
		if not arg or not arg.uri then
			change { people = "nil" }
			return
		end
		local name = ""
		for _, row in all do
			name = if row.uri == arg.uri then row.name :: string else name
		end
		local people: any = { uri = arg.uri, name = name, loading = true, items = {} }
		change { people = people }
		later(500, function()
			local items = {}
			for i, one in PEOPLE do
				items[i] = { id = `person{i}`, name = one, image = if i == 2 then nil else data.cover(i * 4), pending = false }
			end
			people = table.clone(people)
			people.loading, people.items, people.most = false, items, 10
			if (B.local_files:peek() :: B.Local).people then
				change { people = people }
			end
		end)
	end
	answers.local_take_back = function(arg)
		local now = (B.local_files:peek() :: B.Local).people
		if now then
			local people, items = table.clone(now), {}
			for _, one in now.items do
				if one.id ~= arg.id then
					table.insert(items, one)
				end
			end
			people.items = items
			change { people = people }
		end
	end
end
