-- The quick ways: several songs at once, ⌘K, one-letter keys, several
-- playlists at once, the views of the library, and what one keeps.

local function song(i: number, changes: any?): any
	local row: any = {
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:track:{i}`,
		name = `Song {i}`,
		artists = "Somebody",
		album = "Record",
		duration_ms = 61000,
		added = "Today",
		explicit = false,
		playable = true,
		liked = false,
	}
	for key, value in (changes or {}) :: any do
		row[key] = value
	end
	return row
end

local function songs(n: number): { any }
	local rows = {}
	for i = 1, n do
		rows[i] = song(i)
	end
	return rows
end

local function page(changes: any?): any
	local out: any = {
		uri = "spotify:playlist:a",
		kind = "playlist",
		title = "Morning",
		owner = "Someone",
		color = "#336699",
		total = 3,
		duration_ms = 183000,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function player(changes: any?): any
	local out: any = {
		uri = "spotify:track:1",
		row = "r1",
		context = "spotify:playlist:a",
		name = "Song 1",
		artists = "Somebody",
		duration_ms = 61000,
		playing = true,
		waiting = false,
		shuffling = "off", smart = false,
		["repeat"] = "off",
		liked = false,
		volume = 0.5,
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function open(changes: any?, rows: { any }?): any
	local app: any = mount("test_entry.luau")
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("rows", rows or songs(3))
	app:set_state("page", page(changes))
	app:frames(30)
	return app
end

local function last(app: any, name: string): any
	local found = nil
	for _, action in app:state("sent") do
		if action.name == name then
			found = action.arg or true
		end
	end
	return found
end

local function times(app: any, name: string): number
	local n = 0
	for _, action in app:state("sent") do
		n += if action.name == name then 1 else 0
	end
	return n
end

-- Every argument an action was sent with, in order.
local function every(app: any, name: string): { any }
	local out = {}
	for _, action in app:state("sent") do
		if action.name == name then
			table.insert(out, action.arg or true)
		end
	end
	return out
end

local function playlist(key: string, changes: any?): any
	local out: any = {
		id = key,
		uri = `spotify:playlist:{key}`,
		name = `List {key}`,
		owner = "Robin",
		mine = true,
		can_edit = true,
		depth = 0,
		folder = false,
	}
	for name, value in (changes or {}) :: any do
		out[name] = value
	end
	return out
end

-- How many songs are chosen: as many as a copy takes.
local function chosen(app: any): number
	app:key("cmd+c")
	local _, n = app:clipboard():gsub("https://", "")
	return n
end

local function row(i: number): string
	return `role:option "Song {i}, Somebody"`
end

-- Several songs -------------------------------------------------------------

test("Shift and the arrows choose more songs, and the menu is for all of them", function()
	local app = open()
	app:click(row(1))
	expect(chosen(app)).to_be(1)
	app:key("shift+ArrowDown")
	app:key("shift+ArrowDown")
	expect(chosen(app)).to_be(3)
	app:right_click(row(2))
	app:frames(20)
	expect(app:has('"3 songs selected"')).to_be(true)
	app:click('"Play next"')
	expect(last(app, "queue_next")).to_equal { uris = { "spotify:track:1", "spotify:track:2", "spotify:track:3" } }
	expect(app:error()).to_be_nil()
end)

test("an arrow alone chooses one song, and a menu elsewhere takes the choice there", function()
	local app = open()
	app:click(row(1))
	app:key("shift+ArrowDown")
	app:key("ArrowDown")
	expect(chosen(app)).to_be(1)
	app:right_click(row(1))
	app:frames(20)
	expect(app:has('~"selected"')).to_be(false)
	expect(chosen(app)).to_be(1)
end)

test("Enter plays the chosen songs, in one go", function()
	local app = open()
	app:click(row(1))
	app:key("shift+ArrowDown")
	expect(chosen(app)).to_be(2)
	app:key("Enter")
	expect(every(app, "play_songs")).to_equal { { uris = { "spotify:track:1", "spotify:track:2" } } }
	expect(times(app, "play_row") + times(app, "queue_next")).to_be(0)
end)

test("rows that are not loaded yet are meant too", function()
	local rows = songs(3)
	rows[3] = { id = "r3", position = 2, loaded = false }
	local app = open({ can_edit = true, mine = true }, rows)
	app:set_state("playlists", { playlist("b") })
	app:click(row(1))
	app:key("cmd+a")
	local function pick(line: string)
		app:right_click(row(1))
		app:frames(20)
		app:click(`role:menuitem "{line}"`)
		app:frames(20)
	end
	local ids = { "r1", "r2", "r3" }
	pick("Play")
	expect(last(app, "play_songs")).to_equal { ids = ids }
	pick("Play next")
	expect(last(app, "queue_next")).to_equal { ids = ids }
	pick("Add to Liked Songs")
	expect(last(app, "like")).to_equal { ids = ids, on = true }
	pick("Add to playlists…")
	-- A new playlist needs to know its songs.
	expect(app:has("#add-to-new")).to_be(false)
	app:click("#add-to-b")
	app:click("#add-to-done")
	app:frames(20)
	expect(last(app, "playlist_add")).to_equal { playlists = { "spotify:playlist:b" }, ids = ids }
	pick("Remove from this playlist")
	expect(every(app, "playlist_remove")).to_equal { { ids = ids } }
	expect(app:error()).to_be_nil()
end)

test("what can't be played or is liked already is left out", function()
	local app = open(nil, { song(1, { liked = true }), song(2), song(3, { playable = false }) })
	app:click(row(1))
	app:key("cmd+a")
	app:key("Enter")
	expect(last(app, "play_songs")).to_equal { uris = { "spotify:track:1", "spotify:track:2" } }
	app:right_click(row(1))
	app:frames(20)
	app:click('role:menuitem "Add to Liked Songs"')
	expect(every(app, "like")).to_equal { { uris = { "spotify:track:2", "spotify:track:3" }, on = true } }
end)

test("songs are copied, pasted into another playlist, and cut from one's own", function()
	local app = open { can_edit = true, mine = true }
	app:click(row(1))
	app:key("shift+ArrowDown")
	app:key("cmd+c")
	expect(app:clipboard()).to_be("https://open.spotify.com/track/1\nhttps://open.spotify.com/track/2")
	app:key("cmd+x")
	expect(every(app, "playlist_remove")).to_equal { { ids = { "r1", "r2" } } }
	app:set_state("page", page { uri = "spotify:playlist:b", can_edit = true, mine = true })
	app:frames(20)
	app:key("cmd+v")
	expect(last(app, "playlist_add")).to_equal { uri = "spotify:playlist:b", uris = { "spotify:track:1", "spotify:track:2" } }
end)

test("nothing is cut from or pasted into a playlist of somebody else", function()
	local app = open()
	app:click(row(1))
	app:key("cmd+x")
	app:key("Backspace")
	app:key("cmd+v")
	expect(times(app, "playlist_remove")).to_be(0)
	expect(times(app, "playlist_add")).to_be(0)
end)

test("ten thousand songs are chosen at once, and only what is seen is built", function()
	local app = open({ total = 10000 }, songs(10000))
	app:click(row(1))
	local from = os.clock()
	app:key("cmd+a")
	print(`choosing 10,000 songs: {math.round((os.clock() - from) * 1000)} ms`)
	expect(app:count("role:option") < 80).to_be(true)
	app:right_click(row(2))
	app:frames(20)
	expect(app:has('"10000 songs selected"')).to_be(true)
	app:click('role:menuitem "Add to Liked Songs"')
	expect(times(app, "like")).to_be(1)
	expect(#last(app, "like").uris).to_be(10000)
end)

test("songs go between two others by dropping them there", function()
	local app = open { can_edit = true, mine = true }
	app:drag(row(3), row(1))
	app:frames(5)
	local move = last(app, "playlist_move")
	expect(move and move.ids).to_equal { "r3" }
	app:click(row(1))
	app:key("shift+ArrowDown")
	app:drag(row(2), row(3))
	app:frames(5)
	expect(times(app, "playlist_move")).to_be(2)
	expect(last(app, "playlist_move").ids).to_equal { "r1", "r2" }
	expect(app:error()).to_be_nil()
end)

test("a song of the queue is dropped into a place of the open playlist", function()
	local app = open { can_edit = true, mine = true }
	app:resize(1280, 820)
	app:set_state("player", player())
	app:set_state("queue", { { id = "q1", uri = "spotify:track:9", name = "Queued", artists = "Somebody", duration_ms = 61000, queued = true } })
	app:frames(60)
	app:drag('#up-next >> role:listitem "Queued, Somebody"', row(2))
	app:frames(5)
	local add = last(app, "playlist_add")
	expect(add and add.uri).to_be("spotify:playlist:a")
	expect(add.uris).to_equal { "spotify:track:9" }
	expect(add.before == "r2" or add.before == "r3").to_be(true)
	expect(times(app, "playlist_move")).to_be(0)
	-- Where the page is not in its own order, nothing has a place.
	app:set_state("page", page { can_edit = true, mine = true, sort = "title" })
	app:frames(20)
	app:drag('#up-next >> role:listitem "Queued, Somebody"', row(2))
	expect(times(app, "playlist_add")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("songs dropped on a playlist are added to it", function()
	local app = open()
	app:set_state("playlists", { playlist("b") })
	app:frames(20)
	app:click(row(1))
	app:key("shift+ArrowDown")
	app:drag(row(2), '#playlists >> "List b"')
	app:frames(5)
	expect(last(app, "playlist_add")).to_equal { uri = "spotify:playlist:b", uris = { "spotify:track:1", "spotify:track:2" } }
end)

-- The keys ------------------------------------------------------------------

test("one letter likes, shuffles, repeats and mutes", function()
	local app = open()
	app:set_state("player", player())
	app:frames(20)
	app:key("b")
	expect(last(app, "like")).to_equal { uri = "spotify:track:1", on = true }
	app:key("s")
	expect(times(app, "shuffle_step")).to_be(1)
	app:key("r")
	expect(last(app, "repeat")).to_equal { mode = "all" }
	app:key("m")
	expect(last(app, "volume")).to_equal { value = 0 }
	app:set_state("player", player { volume = 0 })
	app:key("m")
	expect(last(app, "volume").value).to_be(0.5)
end)

test("the key M and the speaker bring back the same volume, whichever muted it", function()
	local app = open()
	app:set_state("player", player { volume = 0.35 })
	app:frames(20)
	app:key("m")
	app:set_state("player", player { volume = 0 })
	app:click("#mute")
	expect(last(app, "volume").value).to_be(0.35)
	app:set_state("player", player { volume = 0.8 })
	app:click("#mute")
	app:set_state("player", player { volume = 0 })
	app:key("m")
	expect(last(app, "volume").value).to_be(0.8)
	expect(app:error()).to_be_nil()
end)

-- Goes from one thing to the next until `target` has the keys.
local function reach(app: any, target: string)
	for _ = 1, 30 do
		if app:tree(target):split("\n")[1]:find("focused", 1, true) then
			return
		end
		app:key("Tab")
	end
	error(`Tab does not reach {target}`)
end

test("no shortcut works behind a dialog, the playlist picker, a question or the sheet", function()
	local app = open()
	app:set_state("player", player())
	app:set_state("playlists", { playlist("b") })
	app:frames(20)
	local KEYS = { "m", "s", "b", "r" }
	local function sent(): number
		return times(app, "volume") + times(app, "shuffle_step") + times(app, "like") + times(app, "repeat")
	end
	local function press()
		for _, key in KEYS do
			app:key(key)
		end
	end
	local function deaf(what: string)
		press()
		if sent() > 0 then
			error(`a shortcut worked behind {what}`)
		end
	end

	app:key(" ")
	expect(times(app, "toggle")).to_be(1)

	app:right_click('#playlists >> "List b"')
	app:frames(20)
	app:click('role:menuitem "Delete"')
	app:frames(40)
	reach(app, "#dialog-cancel")
	deaf("a dialog")
	app:click("#dialog-cancel")
	app:frames(40)

	app:right_click(row(2))
	app:frames(20)
	app:click('role:menuitem "Add to playlist"')
	app:frames(30)
	app:click('role:menuitem "Choose playlists…"')
	app:frames(40)
	reach(app, "#add-to-cancel")
	deaf("the picker")
	app:click("#add-to-cancel")
	app:frames(40)

	app:set_state("duplicate", { uri = "spotify:playlist:b", name = "List b", have = 1, total = 1, songs = { "Song 1" } })
	app:frames(40)
	deaf("the question about songs it has")
	app:set_state("duplicate", nil)
	app:frames(40)

	app:key("?")
	app:frames(40)
	deaf("the sheet of shortcuts")
	app:key(" ")
	expect(times(app, "toggle")).to_be(1)
	app:key("Escape")
	app:frames(40)

	-- With nothing over it each works again.
	press()
	expect(sent()).to_be(#KEYS)
	expect(app:error()).to_be_nil()
end)

test("Shift and an arrow go ten seconds on and back", function()
	local app = open()
	app:set_state("player", player { playing = false })
	app:set_state("position", { ms = 30000, stamp = 1, running = false })
	app:frames(20)
	app:key("shift+ArrowRight")
	expect(last(app, "seek")).to_equal { ms = 40000 }
	app:set_state("position", { ms = 5000, stamp = 2, running = false })
	app:frames(5)
	app:key("shift+ArrowLeft")
	expect(last(app, "seek")).to_equal { ms = 0 }
end)

test("letters typed in a field stay in the field", function()
	local app = open()
	app:set_state("player", player())
	app:click("#filter-box")
	app:frames(30)
	app:type("#filter", "bsrm?")
	expect(times(app, "like") + times(app, "shuffle_step") + times(app, "repeat") + times(app, "volume")).to_be(0)
	expect(app:has("#shortcuts")).to_be(false)
end)

test("a question mark shows every shortcut", function()
	local app = open()
	app:key("?")
	app:frames(30)
	expect(app:has("#shortcuts")).to_be(true)
	expect(app:has('"Ten seconds on"')).to_be(true)
	app:key("Escape")
	app:frames(30)
	expect(app:tree("#shortcuts")).to_contain("hidden")
end)

test("End goes to the last song and Home to the top", function()
	local app = open({ total = 400 }, songs(400))
	app:key("End")
	app:frames(60)
	expect(app:has(row(400))).to_be(true)
	app:key("Home")
	app:frames(60)
	expect(app:has(row(1))).to_be(true)
end)

-- Find anything -------------------------------------------------------------

test("command K finds a playlist by a few letters and opens it", function()
	local app = open()
	app:set_state("playlists", { playlist("a"), playlist("b", { name = "Deep focus" }), playlist("c", { name = "Defocus" }) })
	app:command("find-anything")
	app:frames(30)
	app:type("#palette-field", "foc")
	app:frames(5)
	-- A word that starts with it comes before one that only has it.
	app:key("Enter")
	app:frames(30)
	expect(last(app, "open")).to_equal { uri = "spotify:playlist:b" }
	expect(app:tree("#palette-field")).to_contain("hidden")
end)

test("command K runs commands, and passes the rest on to Search", function()
	local app = open()
	app:set_state("player", player())
	app:command("find-anything")
	app:frames(30)
	app:type("#palette-field", "shuffle")
	app:key("Enter")
	app:frames(30)
	expect(times(app, "shuffle_step")).to_be(1)
	app:command("find-anything")
	app:frames(30)
	app:type("#palette-field", "zzz unknown")
	app:frames(5)
	app:key("Enter")
	app:frames(30)
	expect(last(app, "open")).to_equal { uri = "spotify:search" }
	expect(app:text("#search")).to_be("zzz unknown")
	expect(last(app, "search")).to_equal { text = "zzz unknown" }
end)

test("a link pasted into command K opens what it links to", function()
	local app = open()
	app:command("find-anything")
	app:frames(30)
	app:type("#palette-field", "https://open.spotify.com/album/abc123?si=x")
	app:key("Enter")
	app:frames(30)
	expect(last(app, "open")).to_equal { uri = "spotify:album:abc123" }
end)

test("command K answers at once with a thousand playlists", function()
	local app = open()
	local many = {}
	for i = 1, 1000 do
		many[i] = playlist(`n{i}`, { name = `Playlist number {i}` })
	end
	app:set_state("playlists", many)
	app:frames(5)
	app:command("find-anything")
	app:frames(30)
	local from = os.clock()
	app:type("#palette-field", "number 77")
	print(`nine letters in 1,000 playlists: {math.round((os.clock() - from) * 1000)} ms`)
	expect(app:count("role:option") < 60).to_be(true)
	app:key("Enter")
	app:frames(30)
	expect(last(app, "open")).to_equal { uri = "spotify:playlist:n77" }
end)

-- Several playlists ---------------------------------------------------------

test("songs go into every playlist that has a tick", function()
	local app = open()
	app:set_state("playlists", { playlist("b"), playlist("c"), playlist("d", { mine = false, can_edit = false }), playlist("e") })
	app:right_click(row(2))
	app:frames(20)
	app:hover('role:menuitem "Add to playlist"')
	app:frames(40)
	app:click('role:menuitem "Choose playlists…"')
	app:frames(30)
	-- Only those that take songs are there.
	expect(app:has("#add-to-d")).to_be(false)
	expect(app:tree("#add-to-done")).to_contain("disabled")
	app:click("#add-to-e")
	app:click("#add-to-b")
	app:click("#add-to-c")
	app:click("#add-to-c")
	app:click("#add-to-done")
	app:frames(30)
	-- One action for all of them, in the library's order.
	expect(every(app, "playlist_add")).to_equal {
		{ playlists = { "spotify:playlist:b", "spotify:playlist:e" }, uris = { "spotify:track:2" } },
	}
	expect(app:tree("#add-to-field")).to_contain("hidden")
end)

test("Add to playlist ticks the playlists that have the song, while it is open", function()
	local app = open()
	app:set_state("playlists", { playlist("b"), playlist("c") })
	app:right_click(row(2))
	app:frames(20)
	expect(times(app, "add_shown")).to_be(0)
	app:hover('role:menuitem "Add to playlist"')
	app:frames(40)
	expect(every(app, "add_shown")).to_equal { { uris = { "spotify:track:2" } } }
	-- Nothing is ticked before the app knows.
	expect(app:tree('role:menuitem "List c"')).never.to_contain("img")
	app:set_state("holding", {})
	app:frames(5)
	expect(app:tree('role:menuitem "List c"')).never.to_contain("img")
	app:set_state("holding", { ["spotify:playlist:c"] = 1 })
	app:frames(20)
	expect(app:tree('role:menuitem "List c"')).to_contain("img")
	expect(app:tree('role:menuitem "List b"')).never.to_contain("img")
	app:key("Escape")
	app:key("Escape")
	app:frames(40)
	expect(every(app, "add_shown")).to_equal { { uris = { "spotify:track:2" } }, true }
	expect(app:error()).to_be_nil()
end)

test("choosing playlists says how many of the songs each has", function()
	local app = open()
	app:set_state("playlists", { playlist("b"), playlist("c"), playlist("e") })
	app:click(row(1))
	app:key("cmd+a")
	app:frames(10)
	app:right_click(row(2))
	app:frames(20)
	app:click('role:menuitem "Add to playlist"')
	app:frames(20)
	app:click('role:menuitem "Choose playlists…"')
	app:frames(40)
	-- The menu that shuts late does not end what the list asked for.
	expect(last(app, "add_shown")).to_equal { uris = { "spotify:track:1", "spotify:track:2", "spotify:track:3" } }
	app:set_state("holding", { ["spotify:playlist:b"] = 2, ["spotify:playlist:e"] = 3 })
	app:frames(20)
	expect(app:has('#add-to-b >> "Has 2 of 3"')).to_be(true)
	expect(app:has('#add-to-e >> "Has all of them"')).to_be(true)
	expect(app:has('#add-to-c >> ~"Has "')).to_be(false)
	app:click("#add-to-cancel")
	app:frames(30)
	expect(last(app, "add_shown")).to_be(true)
	expect(times(app, "playlist_add")).to_be(0)
end)

test("going on from the menu to the list keeps asking for the same song", function()
	local app = open()
	app:set_state("playlists", { playlist("b") })
	app:right_click(row(1))
	app:frames(20)
	app:hover('role:menuitem "Add to playlist"')
	app:frames(40)
	app:click('role:menuitem "Choose playlists…"')
	app:frames(60)
	expect(last(app, "add_shown")).to_equal { uris = { "spotify:track:1" } }
	app:set_state("holding", { ["spotify:playlist:b"] = 1 })
	app:frames(10)
	expect(app:has('#add-to-b >> "Already added"')).to_be(true)
	app:key("Escape")
	app:frames(30)
	expect(last(app, "add_shown")).to_be(true)
end)

test("playlists are found, ticked and filled with the keyboard alone", function()
	local app = open()
	app:set_state("playlists", { playlist("b", { name = "Morning" }), playlist("c", { name = "Evening" }) })
	app:right_click(row(1))
	app:frames(20)
	app:hover('role:menuitem "Add to playlist"')
	app:frames(40)
	app:click('role:menuitem "Choose playlists…"')
	app:frames(30)
	app:type("#add-to-field", "eve")
	app:frames(5)
	app:key("Enter")
	app:key("cmd+Enter")
	app:frames(20)
	expect(every(app, "playlist_add")).to_equal { { playlists = { "spotify:playlist:c" }, uris = { "spotify:track:1" } } }
end)

-- What one keeps ------------------------------------------------------------

test("a song that is there already is asked about before it goes in again", function()
	local app = open()
	app:set_state("duplicate", { uri = "spotify:playlist:b", name = "List b", have = 1, total = 1, songs = { "Song 1" } })
	app:frames(30)
	expect(app:has('~"is in “List b” already"')).to_be(true)
	app:click("#duplicate-all")
	expect(last(app, "duplicate_answer")).to_equal { add = "all" }
	app:set_state("duplicate", { uri = "spotify:playlist:c", name = "List c", have = 1, total = 3, songs = { "Song 1" } })
	app:frames(30)
	app:click("#duplicate-new")
	expect(last(app, "duplicate_answer")).to_equal { add = "new" }
	app:key("Escape")
	expect(last(app, "duplicate_answer")).to_equal { add = "none" }
	expect(times(app, "duplicate_answer")).to_be(3)
end)

test("a song of Spotify's playlist is hidden, and shown again", function()
	local app = open()
	app:right_click(row(1))
	app:frames(20)
	expect(app:has('"Hide this song"')).to_be(false)
	app:key("Escape")
	app:frames(20)
	app:set_state("page", page { can_hide = true })
	app:set_state("rows", { song(1), song(2, { hidden = true }), song(3) })
	app:frames(20)
	app:right_click(row(1))
	app:frames(20)
	app:click('"Hide this song"')
	expect(last(app, "song_hide")).to_equal { uri = "spotify:track:1", on = true }
	app:frames(20)
	app:double_click(row(2))
	expect(times(app, "play_row")).to_be(0)
	app:right_click(row(2))
	app:frames(20)
	app:click('"Unhide this song"')
	expect(last(app, "song_hide")).to_equal { uri = "spotify:track:2", on = false }
end)

test("the queue is saved as a playlist", function()
	local app = open()
	app:set_state("player", player())
	app:frames(30)
	app:key("q")
	app:frames(30)
	expect(app:has("#save-queue")).to_be(false)
	app:set_state("queue", { { id = "q1", uri = "spotify:track:2", name = "Song 2", artists = "Somebody", duration_ms = 1000, queued = true } })
	app:frames(20)
	app:click("#save-queue")
	expect(times(app, "queue_save")).to_be(1)
end)

test("a new cover goes out with Save, and is forgotten without it", function()
	local app = open()
	local function edit()
		app:click("#more")
		app:frames(20)
		app:click('role:menuitem "Edit details"')
		app:frames(30)
		app:click("#playlist-cover")
		app:set_state("cover", { uri = "spotify:playlist:a", status = "ready", image = "new.png" })
		app:frames(20)
	end
	app:set_state("page", page { mine = true, can_edit = true })
	app:frames(20)
	edit()
	expect(last(app, "cover_choose")).to_equal { uri = "spotify:playlist:a" }
	app:key("Escape")
	app:frames(30)
	expect(times(app, "cover_drop")).to_be(1)
	expect(times(app, "cover_save")).to_be(0)
	app:set_state("cover", nil)
	edit()
	app:click('role:button "Save"')
	app:frames(30)
	expect(times(app, "cover_save")).to_be(1)
	expect(times(app, "cover_drop")).to_be(1)
end)

-- The library ---------------------------------------------------------------

test("rows are one line high when that is chosen", function()
	local app = open()
	local look: any = table.clone(app:state("look") :: any)
	look.compact = true
	app:set_state("look", look)
	app:frames(30)
	expect(app:has(row(1))).to_be(true)
	app:double_click(row(3))
	expect(last(app, "play_row")).to_equal { id = "r3" }
	expect(app:error()).to_be_nil()
end)

-- The sizes of the tiles of the sidebar's grid, each one once.
local function tile_sizes(app: any): (number, { string })
	local n, seen, out = 0, {}, {}
	for size in app:tree("#playlists"):gmatch('button "[^\n]*" %-?%d+,%-?%d+ (%d+x%d+)') do
		n += 1
		if not seen[size] then
			seen[size] = true
			table.insert(out, size)
		end
	end
	return n, out
end

test("the covers of the sidebar are all one size, whatever is added or opened beside them", function()
	local app = open()
	local all = {
		playlist("b"),
		playlist("f", { name = "Folder", uri = "", folder = true, mine = false, can_edit = false }),
		playlist("c", { name = "A name much too long to stand under a cover of that width", depth = 1 }),
		playlist("d", { name = "D" }),
	}
	app:set_state("playlists", all)
	app:set_state("library-view", "grid")
	app:frames(30)
	local n, sizes = tile_sizes(app)
	expect(n >= 4).to_be(true)
	expect(#sizes).to_be(1)

	-- Wide it shows cards, and it comes back to the same tiles.
	app:click("#expand-library")
	app:frames(60)
	app:click("#expand-library")
	app:frames(60)
	local _, back = tile_sizes(app)
	expect(back).to_equal(sizes)

	local more = table.clone(all)
	table.insert(more, 1, playlist("e", { name = "E" }))
	app:set_state("playlists", more)
	app:frames(30)
	local now, after = tile_sizes(app)
	expect(now).to_be(n + 1)
	expect(after).to_equal(sizes)
	app:set_state("library-view", "list")
	expect(app:error()).to_be_nil()
end)

test("a sign says there is no network, and goes once there is", function()
	local app = open()
	expect(app:has("#offline")).to_be(false)
	-- A moment without one says nothing.
	app:set_state("online", false)
	app:frames(20)
	expect(app:has("#offline")).to_be(false)
	app:set_state("online", true)
	app:frames(200)
	expect(app:has("#offline")).to_be(false)

	app:set_state("online", false)
	expect(app:wait("#offline")).to_be(true)
	expect(app:has('role:status "No internet connection"')).to_be(true)
	app:set_state("online", true)
	expect(app:wait("#offline", { gone = true })).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the sheet of shortcuts comes and goes by its menu item", function()
	local app: any = mount("demo.luau")
	app:frames(30)
	app:command("shortcuts")
	app:frames(30)
	expect(app:state("shortcuts-open")).to_be(true)
	app:command("shortcuts")
	expect(app:state("shortcuts-open")).to_be(false)
	expect(app:error()).to_be_nil()
end)
