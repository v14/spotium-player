-- The players: the bar, the lyrics, the full screen and the mini player.

local function list(uri: string, name: string, changes: any?): any
	local out: any = { id = uri, uri = uri, name = name, owner = "Robin", mine = true, can_edit = true, depth = 0, folder = false }
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local LISTS = {
	list("spotify:playlist:a", "Morning"),
	list("folder:1", "Seasons", { folder = true }),
	list("spotify:playlist:b", "Winter", { depth = 1 }),
	list("spotify:playlist:c", "Attic", { owner = "Alex" }),
}

local function page(uri: string, title: string): any
	return {
		uri = uri,
		kind = "playlist",
		title = title,
		total = 0,
		duration_ms = 0,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	}
end

local function song(changes: any?): any
	local out: any = {
		uri = "spotify:track:1",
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

local function open(w: number?): any
	local app: any = mount("test_entry.luau")
	app:resize(w or 1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", LISTS)
	app:set_state("page", page("spotify:playlist:a", "Morning"))
	app:frames(60)
	return app
end

local function sent(app: any, name: string): { any }
	local out = {}
	for _, action in app:state("sent") do
		if action.name == name then
			table.insert(out, action.arg or true)
		end
	end
	return out
end

local SOUND = { speed = 1 }

local function plays(w: number?, changes: any?): any
	local app = open(w)
	app:set_state("settings", SOUND)
	app:set_state("player", song(changes))
	app:set_state("position", { ms = 5000, stamp = 1, running = false })
	app:frames(40)
	return app
end

local function episode(changes: any?): any
	local out: any = { uri = "spotify:episode:9", name = "Part one", artists = "The show", artist_uri = "spotify:show:9", episode = true, duration_ms = 600000 }
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

-- Its left and its right edge.
local function edges(app: any, id: string): (number, number)
	local x, w = app:tree(id):split("\n")[1]:match(" (%-?%d+),%-?%d+ (%d+)x%d+")
	return tonumber(x) :: number, tonumber(x) :: number + tonumber(w) :: number
end

local function rest(app: any, ms: number)
	app:wait("#never", { timeout_ms = ms })
end

test("ten quick skips change the song at once and move nothing", function()
	local app = plays(1280, { color = "#aa3322", image = "demo/covers/cover-01.jpg" })
	app:click("#open-full")
	app:frames(40)
	app:click("#close-full")
	app:frames(40)
	local function places(): any
		local out = {}
		for _, id in { "#toggle", "#next", "#like", "#position", "#now-title", "#now-artist", "#now-cover", "#like-now" } do
			-- Its node, its left edge and its top, and how high it is: a
			-- name may be longer than another.
			local line = app:tree(id):split("\n")[1]
			out[id] = { line:match("^@%d+"), line:match(" (%d+,%d+) %d+x%d+"), line:match(" %d+,%d+ %d+x(%d+)") }
		end
		return out
	end
	-- Every other song is one Smart Shuffle put in.
	app:set_state("mixed", { "spotify:track:2", "spotify:track:4", "spotify:track:6", "spotify:track:8" })
	app:frames(20)
	local before = places()
	for i = 1, 10 do
		app:click("#next")
		-- Short and long names, with and without a picture that is there.
		local name = if i % 2 == 0 then `Song {i}` else `A song whose name is far too long to fit in the bar, number {i}`
		app:set_state("player", song({
			uri = `spotify:track:{i}`,
			name = name,
			artists = if i % 3 == 0 then "Me" else "Somebody and somebody else",
			color = if i % 2 == 0 then "#22aa33" else "#3322aa",
			image = `demo/covers/cover-0{i % 9 + 1}.jpg`,
			waiting = i % 4 == 0,
		}))
		app:set_state("position", { ms = 0, stamp = i + 1, running = false })
		app:frames(1)
		-- The very next frame has it, once, with nothing left of the last.
		expect(app:text("#now-title")).to_be(name)
		expect(app:text("#now-name")).to_be(name)
		expect(app:count("#now-title")).to_be(1)
		expect(app:count("#now-name")).to_be(1)
		expect(app:count("#now-cover")).to_be(1)
		expect(places()).to_equal(before)
		-- The colour waits for the song one stays with.
		expect(app:state("wash")).to_be("#aa3322")
	end
	expect(#sent(app, "next")).to_be(10)
	rest(app, 400)
	app:frames(60)
	expect(app:state("wash")).to_be("#22aa33")
	expect(app:text("#now-title")).to_be("Song 10")
	expect(places()).to_equal(before)
	expect(app:error()).to_be_nil()
end)

test("the title and the artist lead to their pages when the app says where", function()
	local app = plays()
	app:click("#now-title")
	expect(#sent(app, "open")).to_be(0)
	app:set_state("player", song({ album_uri = "spotify:album:1", artist_uri = "spotify:artist:1" }))
	app:frames(2)
	app:click("#now-title")
	app:click("#now-artists")
	expect(sent(app, "open")[1].uri).to_be("spotify:album:1")
	expect(sent(app, "open")[2].uri).to_be("spotify:artist:1")
end)

test("each artist of a song leads to their own page", function()
	local app = plays()
	app:set_state(
		"player",
		song({
			artists = "Ada, Bo, Cy",
			artist_uri = "spotify:artist:a",
			by = { { name = "Ada", uri = "spotify:artist:a" }, { name = "Bo", uri = "spotify:artist:b" }, { name = "Cy" } },
		})
	)
	app:frames(4)
	expect(app:text("#now-artists")).to_be("Ada, Bo, Cy")
	app:click('#now-artists >> role:link "Bo"')
	app:click('#now-artists >> role:link "Ada"')
	expect(sent(app, "open")[1].uri).to_be("spotify:artist:b")
	expect(sent(app, "open")[2].uri).to_be("spotify:artist:a")
	-- And back to a song by one.
	app:set_state("player", song({ artists = "Dee", artist_uri = "spotify:artist:d" }))
	app:frames(4)
	expect(app:text("#now-artists")).to_be("Dee")
	app:click("#now-artists")
	expect(sent(app, "open")[3].uri).to_be("spotify:artist:d")
	expect(app:error()).to_be_nil()
end)

test("the full screen player opens, fades its controls and leaves with Escape", function()
	local app = plays()
	expect(app:has("#full")).to_be(false)
	app:click("#open-full")
	app:frames(40)
	expect(app:text("#full-title")).to_be("Song 1")
	app:click("#full-next")
	expect(#sent(app, "next")).to_be(1)
	app:click("#full-lyrics")
	app:frames(20)
	expect(sent(app, "lyrics_shown")[1].on).to_be(true)
	expect(app:has("#full-side")).to_be(true)
	app:click("#full-queue")
	app:frames(20)
	expect(sent(app, "lyrics_shown")[2].on).to_be(false)
	app:click("#full-queue")
	app:frames(20)
	expect(app:has("#full-side")).to_be(false)
	rest(app, 3300)
	app:frames(60)
	expect(app:state("full-awake")).to_be(false)
	app:hover("#full-cover")
	app:frames(2)
	expect(app:state("full-awake")).to_be(true)
	app:key("escape")
	app:frames(40)
	expect(app:has("#full")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("the controls stay on the full screen while the song is paused", function()
	local app = plays(1280, { playing = false })
	app:command("full-screen-player")
	app:frames(40)
	rest(app, 3300)
	app:frames(10)
	expect(app:state("full-awake")).to_be(true)
end)

test("the mini player is a window that closes both ways", function()
	local app = plays()
	expect(app:window("mini")).to_be_nil()
	app:click("#open-mini")
	expect(sent(app, "mini_player")[1].on).to_be(true)
	app:set_state("mini", true)
	app:frames(20)
	local mini = app:window("mini")
	expect(mini:text("#mini-title")).to_be("Song 1")
	-- The cover lies inside the window, as high as the line.
	expect(mini:tree("#mini-cover"):split("\n")[1]:match(" (%d+,%d+ %d+x%d+)")).to_be("12,12 124x124")
	mini:click("#mini-toggle")
	expect(#sent(app, "toggle")).to_be(1)
	mini:resize(320, 460)
	mini:frames(20)
	expect(mini:has("#mini-shuffle")).to_be(true)
	mini:click("#close-mini")
	app:frames(10)
	expect(sent(app, "mini_player")[2].on).to_be(false)
	app:set_state("mini", false)
	app:frames(10)
	expect(app:window("mini")).to_be_nil()
	expect(app:error()).to_be_nil()
end)

test("the sleep timer is set, counts down and is turned off", function()
	local app = plays()
	app:click("#sleep")
	app:frames(20)
	app:click('role:menuitem >> "15 minutes"')
	expect(sent(app, "sleep")[1].minutes).to_be(15)
	app:set_state("sleep", { mode = "time", left_ms = 900000, stamp = 1 })
	app:frames(2)
	expect(app:text("#sleep-left")).to_be("15:00")
	rest(app, 1200)
	app:frames(2)
	-- A second or a few, on a busy Mac.
	expect(app:text("#sleep-left"):match("^14:5%d$") ~= nil).to_be(true)
	-- With the song paused, its end comes no nearer.
	app:set_state("sleep", { mode = "end", left_ms = 60000, counting = false, stamp = 2 })
	app:frames(2)
	rest(app, 1200)
	app:frames(2)
	expect(app:text("#sleep-left")).to_be("1:00")
	app:click("#sleep")
	app:frames(20)
	app:click('role:menuitem >> "Turn off the timer"')
	expect(sent(app, "sleep")[2].minutes).to_be_nil()
	expect(sent(app, "sleep")[2].end_of_song).to_be_nil()
end)

test("an episode has its speed and 15 seconds in place of shuffle and repeat", function()
	local app = plays(1280, episode())
	expect(app:has("#shuffle")).to_be(false)
	expect(app:has("#repeat")).to_be(false)
	app:click("#forward-15")
	app:click("#back-15")
	expect(sent(app, "skip")[1].seconds).to_be(15)
	expect(sent(app, "skip")[2].seconds).to_be(-15)
	app:click("#speed")
	app:frames(20)
	app:click('role:menuitemradio >> "1.5×"')
	expect(sent(app, "set")[1]).to_equal({ name = "speed", value = 1.5 })
	-- Another device makes the sound: the speed here does nothing.
	app:set_state("player", song(episode({ device = "Kitchen" })))
	app:frames(20)
	app:click("#speed")
	app:frames(20)
	expect(app:tree('role:menuitemradio >> "1.5×"'):find("hidden") ~= nil).to_be(true)
	app:set_state("player", song())
	app:frames(4)
	expect(app:has("#shuffle")).to_be(true)
	expect(app:has("#speed")).to_be(false)
end)

test("the position runs as fast as the app says", function()
	local app = plays(1280, episode())
	app:set_state("position", { ms = 60000, stamp = 2, running = true, rate = 3 })
	rest(app, 1100)
	app:frames(2)
	local at = tonumber(app:tree("#position"):match("1:(%d%d) of 10:00"))
	expect(at ~= nil and at >= 3 and at <= 5).to_be(true)
end)

test("a chapter is gone to with a press", function()
	local app = plays(1280, episode())
	expect(app:has("#chapters")).to_be(false)
	app:set_state("chapters", {
		uri = "spotify:episode:9",
		items = { { ms = 0, title = "Hello" }, { ms = 120000, title = "The middle" } },
	})
	app:frames(4)
	app:click('#chapters >> "The middle"')
	expect(sent(app, "seek")[1].ms).to_be(120000)
	-- Of another episode: not this one's.
	app:set_state("chapters", { uri = "spotify:episode:8", items = { { ms = 0, title = "Hello" } } })
	app:frames(4)
	expect(app:has("#chapters")).to_be(false)
end)

test("an episode's transcript is read while it shows", function()
	local app = plays(1280, episode())
	app:click("#open-lyrics")
	app:frames(20)
	expect(#sent(app, "lyrics_shown")).to_be(0)
	expect(sent(app, "transcript_shown")[1].on).to_be(true)
	app:set_state("spoken", {
		uri = "spotify:episode:9",
		status = "ready",
		lines = { { ms = 0, text = "Welcome", heading = true }, { ms = 9000, text = "So who sent it?", heading = false } },
	})
	app:frames(30)
	app:click('#page-transcript >> "So who sent it?"')
	expect(sent(app, "seek")[1].ms).to_be(9000)
	app:click("#open-lyrics")
	app:frames(40)
	expect(sent(app, "transcript_shown")[2].on).to_be(false)
end)

test("the full screen player hands over to the mini player", function()
	local app = plays(860)
	app:click("#player-more")
	app:frames(20)
	app:click('"Full screen player"')
	app:frames(40)
	app:click("#full-mini")
	app:frames(40)
	expect(app:has("#full")).to_be(false)
	expect(sent(app, "mini_player")[1].on).to_be(true)
end)

test("a narrow player bar keeps its parts apart and folds the rest into a menu", function()
	local app = plays()
	app:set_state("account", { folders = true, jam = true, prompted = true })
	app:set_state("friends", { { id = "ana", name = "Ana", song = "Song 9", artists = "Somebody", uri = "spotify:track:9", playing = false, at = 0 } })
	app:set_state("mixed", { "spotify:track:1" })
	for _, width in { 1600, 1440, 1280, 1160, 1020, 940, 860 } do
		app:resize(width, 620)
		app:frames(40)
		local left = math.huge
		for _, id in { "#open-now", "#open-lyrics", "#open-queue", "#player-more", "#open-devices", "#mute", "#open-mini", "#open-full" } do
			if app:has(id) then
				left = math.min(left, (edges(app, id)))
			end
		end
		local line, line_end = edges(app, "#position")
		expect(left - line_end > 28).to_be(true)
		local _, like = edges(app, "#like")
		expect(line - like > 28).to_be(true)
	end
	expect(app:has("#open-jam")).to_be(true)
	app:click("#player-more")
	app:frames(20)
	for _, words in { "Add to playlists", "Now Playing", "Full screen player", "Sleep timer", "Jam", "Mini player" } do
		expect(app:has(`"{words}"`)).to_be(true)
	end
	app:click('"Jam"')
	app:frames(40)
	expect(app:has("#jam-start")).to_be(true)
	expect(app:state("jam-open")).to_be(true)
	app:key("Escape")
	app:frames(40)
	expect(app:state("jam-open")).to_be(false)
	-- Its button has no room, and it opens all the same.
	app:click("#player-more")
	app:frames(20)
	app:click('"Sleep timer"')
	app:frames(40)
	app:click('role:menuitem >> "15 minutes"')
	expect(sent(app, "sleep")[1].minutes).to_be(15)
	app:frames(40)
	expect(app:tree('role:menuitem >> "15 minutes"')).to_contain("hidden")
	expect(app:error()).to_be_nil()
end)

test("F shows the lyrics on the full screen, and L and Q work there too", function()
	local app = plays()
	app:key("f")
	app:frames(60)
	expect(app:has("#full")).to_be(true)
	expect(app:tree("#full-side")).to_contain("Lyrics")
	app:key("q")
	app:frames(40)
	expect(app:tree("#full-side")).to_contain("Queue")
	expect(app:has("#aside >> #queue")).to_be(false)
	app:key("l")
	app:frames(40)
	expect(app:tree("#full-side")).to_contain("Lyrics")
	expect(app:has("#lyrics")).to_be(false)
	app:key("f")
	app:frames(40)
	expect(app:has("#full")).to_be(false)
	-- Outside it they open where they always do.
	app:key("l")
	app:frames(40)
	expect(app:has("#lyrics")).to_be(true)
	expect(app:has("#full")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("dialogs, the palette and messages show over the full screen player", function()
	local app = plays()
	app:key("f")
	app:frames(60)
	app:command("find-anything")
	app:frames(40)
	expect(app:tree("#palette-field")).never.to_contain("hidden")
	app:key("Escape")
	app:frames(40)
	expect(app:tree("#palette-field")).to_contain("hidden")
	-- Only the palette went.
	expect(app:has("#full")).to_be(true)
	app:set_state("notice", { id = "n1", text = "Added to Focus", tone = "info" })
	app:frames(20)
	expect(app:text("#notice")).to_contain("Added to Focus")
	expect(app:tree("#notice")).never.to_contain("invisible")
	app:command("back")
	app:frames(40)
	expect(app:has("#full")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("in a small window the lyrics take the place of the panel", function()
	local app = plays(860)
	app:click("#player-more")
	app:frames(20)
	app:click('"Now Playing"')
	app:frames(40)
	expect(app:has("#now-cover")).to_be(true)
	app:click("#open-lyrics")
	app:frames(60)
	expect(app:has("#lyrics")).to_be(true)
	expect(app:has("#now-cover")).to_be(false)
end)

test("lyrics move beside the page, are translated and tried again", function()
	local app = plays()
	app:click("#open-lyrics")
	app:frames(20)
	app:set_state("lyrics", {
		uri = "spotify:track:1",
		status = "ready",
		synced = true,
		languages = { { id = "es", label = "Español" } },
		language = "es",
		lines = { { ms = 1000, text = "First words", translation = "Primeras palabras" }, { ms = 40000, text = "Last words" } },
	})
	app:frames(30)
	expect(app:has('#lyrics >> "Primeras palabras"')).to_be(true)
	app:click("#lyrics-beside")
	app:frames(40)
	expect(app:has("#lyrics")).to_be(false)
	expect(app:has('#lyrics-pane >> "First words"')).to_be(true)
	app:click("#translate-pane")
	app:frames(20)
	app:click('role:menuitemradio >> "No translation"')
	expect(#sent(app, "lyrics_language")).to_be(1)
	app:set_state("lyrics", { uri = "spotify:track:1", status = "failed", synced = false, lines = {} })
	app:frames(30)
	local asked = #sent(app, "lyrics_shown")
	app:click("#retry-lyrics")
	expect(#sent(app, "lyrics_retry")).to_be(1)
	expect(#sent(app, "lyrics_shown")).to_be(asked)
	-- They open where they were last.
	app:click("#open-lyrics")
	app:frames(40)
	expect(app:has("#lyrics-pane")).to_be(false)
	app:click("#open-lyrics")
	app:frames(40)
	expect(app:has("#lyrics-pane")).to_be(true)
	expect(app:has("#lyrics")).to_be(false)
end)

test("the visualiser is measured only while it shows", function()
	local app = plays()
	local function on(): boolean
		local all = sent(app, "visualiser_shown")
		return #all > 0 and all[#all].on
	end
	expect(on()).to_be(true)
	app:click("#toggle-visualiser")
	app:frames(40)
	expect(on()).to_be(false)
	app:click("#toggle-visualiser")
	app:frames(40)
	expect(on()).to_be(true)
	app:set_state("spotify_app", { installed = true, on = true, status = "on" })
	app:frames(40)
	expect(on()).to_be(false)
	app:set_state("spotify_app", { installed = true, on = false, status = "off" })
	app:frames(4)
	expect(on()).to_be(true)
	app:set_state("player", song({ playing = false }))
	app:frames(40)
	expect(on()).to_be(false)
	app:set_state("player", song())
	app:frames(40)
	expect(on()).to_be(true)
	app:click("#close-aside")
	rest(app, 500)
	app:frames(20)
	expect(on()).to_be(false)
end)

test("the cover in Now Playing hides the visualiser and brings it back", function()
	local app = plays()
	expect(app:has("#now-visualiser")).to_be(true)
	expect(app:tree("#now-cover-button")).to_contain('button "Hide the visualiser"')
	app:click("#now-cover-button")
	app:frames(40)
	expect(app:has("#now-visualiser")).to_be(false)
	-- The button by the title says the same.
	expect(app:tree("#now-cover-button")).to_contain('button "Show the visualiser"')
	expect(app:tree("#toggle-visualiser")).to_contain('button "Show the visualiser"')
	for _ = 1, 200 do
		if (app:tree("#now-cover-button") :: string):find("^[^\n]*focused") then
			break
		end
		app:key("Tab")
	end
	app:key("Enter")
	app:frames(40)
	expect(app:has("#now-visualiser")).to_be(true)
	app:key("Space")
	app:frames(40)
	expect(app:has("#now-visualiser")).to_be(false)
	app:click("#now-cover-button")
	-- The cover's menu is where it was.
	app:right_click("#now-cover-button")
	app:frames(20)
	expect(app:has('role:menuitem >> "Add to queue"')).to_be(true)
	app:key("Escape")
	app:frames(20)
	-- Another device's sound cannot be shown, so there is nothing to hide.
	app:set_state("spotify_app", { installed = true, on = true, status = "on" })
	app:frames(40)
	expect(app:has("#now-visualiser")).to_be(false)
	expect(app:tree("#now-cover-button")).to_contain('button "Cover"')
	app:click("#now-cover-button")
	app:set_state("spotify_app", { installed = true, on = false, status = "off" })
	app:frames(40)
	expect(app:has("#now-visualiser")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the small bars follow the sound only while they show and it can be heard", function()
	local app = plays()
	local function on(): boolean
		local all = sent(app, "beat_shown")
		return #all > 0 and all[#all].on
	end
	-- One reading, however many of them there are.
	expect(on()).to_be(true)
	expect(#sent(app, "beat_shown")).to_be(1)
	app:click("#open-queue")
	app:frames(40)
	expect(#sent(app, "beat_shown")).to_be(1)
	local function rests(name: string, off: any, back: any)
		app:set_state(name, off)
		app:frames(20)
		expect(on()).to_be(false)
		app:set_state(name, back)
		app:frames(20)
		expect(on()).to_be(true)
	end
	rests("player", song({ playing = false }), song())
	rests("spotify_app", { installed = true, on = true, status = "on" }, { installed = true, on = false, status = "off" })
	local look = app:state("look")
	local still = table.clone(look)
	still.reduce_motion = true
	rests("look", still, look)
	-- Out of view, nothing is measured for them.
	app:click("#open-queue")
	app:frames(40)
	app:set_state("library-folded", true)
	app:set_state("playlists", {})
	app:frames(40)
	expect(on()).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("the devices show the Spotify app and what it is doing", function()
	local app = plays()
	app:set_state("devices", {})
	app:click("#open-devices")
	app:frames(20)
	expect(app:has("#spotify-app")).to_be(false)
	app:set_state("spotify_app", { installed = true, on = false, status = "off" })
	app:frames(10)
	app:click("#spotify-app")
	expect(sent(app, "spotify_app")[1].on).to_be(true)
	app:set_state("spotify_app", { installed = true, on = true, status = "starting" })
	app:frames(4)
	expect(app:text("#spotify-app-status")).to_be("Starting…")
end)

test("Now Playing says who the artist is and who made the song", function()
	local app = plays(1280, { artist_uri = "spotify:artist:1" })
	expect(sent(app, "now_shown")[1].on).to_be(true)
	expect(app:has("#about-artist")).to_be(false)
	-- On its way, then one part after the other.
	app:set_state("about", { uri = "spotify:track:1", loading = true, credits = {} })
	app:frames(10)
	expect(app:has("#about-artist")).to_be(false)
	app:set_state("about", {
		uri = "spotify:track:1",
		loading = true,
		artist = { uri = "spotify:artist:1", name = "The Ferries", text = "Four friends.", listeners = "1,204,331" },
		credits = {},
	})
	app:frames(10)
	expect(app:text("#about-name")).to_be("The Ferries")
	expect(app:text("#about-listeners")).to_be("1,204,331 monthly listeners")
	expect(app:text("#about-text")).to_be("Four friends.")
	expect(app:has("#credits")).to_be(false)
	app:set_state("about", {
		uri = "spotify:track:1",
		loading = false,
		artist = { uri = "spotify:artist:1", name = "The Ferries" },
		credits = {
			{ title = "Performers", people = { { name = "The Ferries", roles = "Vocals", uri = "spotify:artist:1" } } },
			{ title = "Writers", people = { { name = "The Ferries", roles = "Composer", uri = "spotify:artist:1" }, { name = "Ada Marsh" } } },
		},
	})
	app:frames(10)
	expect(app:has("#about-text")).to_be(false)
	-- Everybody stands there once, with all they did.
	expect(app:has('#credits >> "Vocals, Composer"')).to_be(true)
	expect(app:has('#credits >> "Writers"')).to_be(true)
	app:click("#about-artist")
	app:click("#see-credits")
	expect(sent(app, "open")[1].uri).to_be("spotify:artist:1:about")
	expect(sent(app, "open")[2].uri).to_be("spotify:track:1:credits")
	expect(app:error()).to_be_nil()
end)

test("what is known of the song before is not said of the next", function()
	local app = plays(1280)
	local function about(uri: string, loading: boolean)
		app:set_state("about", { uri = uri, loading = loading, credits = { { people = { { name = "Ada Marsh" } } } } })
		app:frames(10)
	end
	about("spotify:track:9", false)
	expect(app:has("#credits")).to_be(false)
	about("spotify:track:1", false)
	expect(app:has("#credits")).to_be(true)
	-- An artist that could not be read leaves nothing behind.
	expect(app:has("#about-artist")).to_be(false)
	app:set_state("player", song(episode()))
	app:frames(10)
	expect(app:has("#credits")).to_be(false)
	-- Closed, the panel needs nothing read.
	app:click("#close-aside")
	app:frames(40)
	expect(sent(app, "now_shown")[2].on).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("while the DJ talks, every player says so and can pick something else", function()
	local app = plays(1280, { is_dj = true, dj = "Here is something slow." })
	app:set_state("mini", true)
	app:frames(30)
	expect(app:text("#dj")).to_be("The DJ is talking")
	app:click("#dj-next")
	-- Now Playing has the words, which are not said twice.
	expect(app:text("#dj-said")).to_be("Here is something slow.")
	expect(app:has("#dj-words")).to_be(false)
	app:click("#dj-next-now")
	app:click("#open-now")
	app:frames(40)
	expect(app:text("#dj-words")).to_be("Here is something slow.")

	local mini = app:window("mini")
	expect(mini:text("#mini-dj")).to_be("The DJ is talking")
	expect(mini:has("#mini-title")).to_be(false)
	mini:click("#mini-dj-next")
	mini:resize(320, 460)
	mini:frames(30)
	expect(mini:text("#mini-dj-words")).to_be("Here is something slow.")
	expect(mini:tree("#mini-shuffle")).to_contain("disabled")

	app:click("#open-full")
	app:frames(40)
	expect(app:text("#full-dj")).to_be("The DJ is talking")
	expect(app:text("#full-dj-words")).to_be("Here is something slow.")
	expect(app:tree("#full-shuffle")).to_contain("disabled")
	expect(app:tree("#full-repeat")).to_contain("disabled")
	app:click("#full-dj-next")
	expect(#sent(app, "dj_next")).to_be(4)

	-- The song starts.
	app:set_state("player", song { is_dj = true })
	app:frames(40)
	mini:frames(40)
	expect(app:text("#full-title")).to_be("Song 1")
	expect(app:has("#full-dj-words")).to_be(false)
	expect(mini:text("#mini-title")).to_be("Song 1")
	expect(app:error()).to_be_nil()
end)
