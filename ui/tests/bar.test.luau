-- Where the parts of the player bar lie, in the real glass.

local function song(changes: any?): any
	local out: any = {
		uri = "spotify:track:1",
		context = "spotify:playlist:a",
		name = "Song 1",
		artists = "Somebody",
		duration_ms = 61000,
		playing = true,
		waiting = false,
		shuffling = "off",
		smart = true,
		["repeat"] = "off",
		liked = false,
		volume = 0.5,
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function open(w: number?, h: number?): any
	local app: any = mount("test_entry.luau")
	app:resize(w or 1280, h or 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("settings", { speed = 1 })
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

type Box = { x: number, y: number, right: number, bottom: number, w: number, h: number }

local function box(app: any, target: string): Box
	local line = app:tree(target):split("\n")[1]
	local x, y, w, h = line:match(" (%-?%d+),(%-?%d+) (%d+)x(%d+)")
	if not x then
		error(`{target} has no box: {line}`)
	end
	local left, top, wide, high = tonumber(x) :: number, tonumber(y) :: number, tonumber(w) :: number, tonumber(h) :: number
	return { x = left, y = top, right = left + wide, bottom = top + high, w = wide, h = high }
end

local function holds(app: any, outer: string, inner: string)
	local out, own = box(app, outer), box(app, inner)
	if own.w == 0 or own.x < out.x - 1 or own.right > out.right + 1 or own.y < out.y - 1 or own.bottom > out.bottom + 1 then
		error(`{inner} lies at {own.x},{own.y} {own.w}x{own.h}, out of {outer} at {out.x},{out.y} {out.w}x{out.h}`)
	end
end

-- A slider's track is as long as the slider, and halfway down it.
local function sound(app: any, id: string)
	holds(app, id, `{id}-track`)
	local out, track = box(app, id), box(app, `{id}-track`)
	expect(math.abs(out.w - track.w) <= 1).to_be(true)
	expect(math.abs((out.y + out.bottom) - (track.y + track.bottom)) <= 2).to_be(true)
end

local WIDTHS = { 1720, 1440, 1280, 1200, 1080, 960, 860, 760 }

test("the sliders' tracks lie in the sliders before the first song, with it and after", function()
	local app = open(1200, 1232)
	local function check()
		sound(app, "#position")
		sound(app, "#volume")
	end
	check()
	app:set_state("player", song())
	app:frames(40)
	check()
	app:set_state("player", song({ uri = "spotify:track:2", name = "Song 2", playing = false }))
	app:frames(40)
	check()
	app:click("#open-now")
	app:frames(40)
	check()
	app:click("#open-queue")
	app:frames(40)
	check()
	app:set_state("player", nil)
	app:frames(40)
	check()
	expect(app:error()).to_be_nil()
end)

test("the bar is laid out as one expects at every width", function()
	local app = open()
	app:set_state("account", { folders = true, jam = true, prompted = true })
	app:set_state("friends", {})
	app:set_state("player", song())
	for _, width in WIDTHS do
		app:resize(width, 820)
		app:frames(40)
		sound(app, "#position")
		sound(app, "#volume")
		-- The line is under the buttons, and both are in the middle.
		local bar, line, toggle, volume = box(app, "#player"), box(app, "#position"), box(app, "#toggle"), box(app, "#volume")
		local middle = bar.x + bar.w / 2
		expect(math.abs(line.x + line.w / 2 - middle) <= 2).to_be(true)
		expect(math.abs(toggle.x + toggle.w / 2 - middle) <= 2).to_be(true)
		expect(line.y >= toggle.bottom - 2).to_be(true)
		-- The times stand at its ends, level with it.
		local length = box(app, "#position-length")
		expect(length.x >= line.right and length.x - line.right <= 12).to_be(true)
		expect(math.abs((length.y + length.bottom) - (line.y + line.bottom)) <= 2).to_be(true)
		-- The volume shows, clear of the line and in the bar.
		expect(volume.w >= 32).to_be(true)
		expect(box(app, "#mute").x > length.right).to_be(true)
		expect(volume.right <= bar.right).to_be(true)
	end
	expect(app:error()).to_be_nil()
end)

test("the volume has a bar one can use in the smallest window Spotium is worn in", function()
	local app = open(1200, 1232)
	app:set_state("player", song())
	app:frames(40)
	expect(box(app, "#volume").w >= 60).to_be(true)
	app:resize(960, 986)
	app:frames(40)
	expect(box(app, "#volume").w >= 60).to_be(true)
end)

test("the dots under shuffle and repeat lie under them", function()
	local app = open(1200, 1232)
	app:set_state("player", song({ shuffling = "smart", ["repeat"] = "all" }))
	app:frames(40)
	for _, id in { "#shuffle", "#repeat" } do
		holds(app, id, `{id}-dot`)
	end
	app:click("#open-full")
	app:frames(40)
	for _, id in { "#full-shuffle", "#full-repeat" } do
		holds(app, id, `{id}-dot`)
	end
end)

test("the full screen and the mini player have their tracks in place", function()
	local app = open(1200, 1232)
	app:set_state("player", song())
	app:frames(40)
	app:click("#open-full")
	app:frames(40)
	sound(app, "#full-position")
	app:key("Escape")
	app:frames(40)
	app:click("#open-mini")
	app:set_state("mini", true)
	app:frames(20)
	local mini: any = app:window("mini")
	for _, size in { { 320, 460 }, { 420, 160 } } do
		mini:resize(size[1], size[2])
		mini:frames(20)
		sound(mini, "#mini-position")
	end
end)

test("shuffle says what a press does, and each press goes out as one step", function()
	local app = open()
	local NEXT = {
		{ mode = "off", smart = true, words = "Turn on shuffle" },
		{ mode = "on", smart = true, words = "Turn on Smart Shuffle" },
		{ mode = "smart", smart = true, words = "Turn off Smart Shuffle" },
		{ mode = "on", smart = false, words = "Turn off shuffle" },
	}
	for i, one in NEXT do
		app:set_state("player", song({ shuffling = one.mode, smart = one.smart }))
		app:frames(10)
		expect(app:tree("#shuffle")).to_contain(one.words)
		app:click("#shuffle")
		expect(#sent(app, "shuffle_step")).to_be(i)
	end
	-- What it says shows over it too, though the words change.
	app:hover("#shuffle")
	app:wait(900)
	app:frames(20)
	expect(app:has('"Turn off shuffle"')).to_be(true)
end)

test("the time at the end turns to what is left, and back", function()
	local app = open()
	app:set_state("player", song({ playing = false }))
	app:set_state("position", { ms = 11000, stamp = 1, running = false })
	app:frames(20)
	expect(app:text("#position-length")).to_be("1:01")
	app:click("#position-length")
	app:frames(5)
	expect(app:text("#position-length")).to_be("-0:50")
	app:click("#position-length")
	app:frames(5)
	expect(app:text("#position-length")).to_be("1:01")
end)

test("the wheel over the volume turns it, up for louder", function()
	local app = open()
	app:set_state("player", song())
	app:frames(20)
	app:scroll("#volume", -20)
	app:scroll("#mute", 20)
	local out = sent(app, "volume")
	expect(#out).to_be(2)
	expect(math.abs(out[1].value - 0.55) < 0.001).to_be(true)
	expect(math.abs(out[2].value - 0.45) < 0.001).to_be(true)
end)

test("the visualiser lies over the foot of the cover and takes no room", function()
	local app = open(1280)
	app:set_state("player", song({ playing = false }))
	app:frames(40)
	local function parts(): any
		return { box(app, "#now-cover"), box(app, "#now-name"), box(app, "#like-now") }
	end
	local before = parts()
	expect(app:has("#now-visualiser")).to_be(false)
	app:set_state("player", song({ playing = true }))
	app:frames(60)
	expect(parts()).to_equal(before)
	holds(app, "#now-cover", "#now-visualiser-over")
	holds(app, "#now-visualiser-over", "#now-visualiser")
	local cover, bars = box(app, "#now-cover"), box(app, "#now-visualiser")
	expect(bars.h >= 30).to_be(true)
	expect(cover.bottom - bars.bottom <= 16).to_be(true)
	app:click("#now-cover-button")
	app:frames(40)
	expect(app:has("#now-visualiser")).to_be(false)
	expect(parts()).to_equal(before)
end)

test("the sleep timer stands with the buttons at the end, and play in the middle", function()
	local app = open(1280)
	app:set_state("account", { folders = true, jam = true, prompted = true })
	app:set_state("player", song())
	app:frames(40)
	for _, timer in { 0, 1 } do
		app:set_state("sleep", if timer == 1 then { mode = "time", left_ms = 5400000, stamp = 1 } else nil)
		for _, size in { { 1720, 1100 }, { 1280, 820 }, { 1200, 1232 }, { 1100, 820 }, { 960, 986 }, { 860, 620 } } do
			app:resize(size[1], size[2])
			app:frames(40)
			local toggle = box(app, "#toggle")
			if math.abs(toggle.x + toggle.right - size[1]) > 4 then
				error(`play lies at {toggle.x} to {toggle.right} in {size[1]}`)
			end
			local volume = box(app, "#volume")
			-- As short as it was in a bar this narrow, and no shorter.
			if volume.w < (if size[1] >= 1100 then 60 else 32) then
				error(`the volume is {volume.w} wide in {size[1]}, timer {timer}`)
			end
			holds(app, "#player", "#volume")
			-- All of the buttons are there, in place of a menu.
			expect(app:has("#open-mini")).to_be(size[1] >= 1200)
			if size[1] >= 1200 then
				expect(app:has("#player-more")).to_be(false)
				holds(app, "#player", "#sleep")
				local sleep = box(app, "#sleep")
				local queue, devices = box(app, "#open-queue"), box(app, "#open-devices")
				if sleep.x < queue.right or sleep.right > devices.x then
					error(`the timer lies at {sleep.x} to {sleep.right} in {size[1]}, beside {queue.right} and {devices.x}`)
				end
			else
				expect(app:has("#player-more")).to_be(true)
			end
		end
	end
	expect(app:error()).to_be_nil()
end)

test("the queue has a tab for what was heard, whose songs play and like", function()
	local app = open()
	local function item(id: string, changes: any?): any
		local out: any = { id = id, uri = `spotify:track:{id}`, name = `Song {id}`, artists = "Somebody", duration_ms = 61000, queued = false, liked = false }
		for key, value in (changes or {}) :: any do
			out[key] = value
		end
		return out
	end
	app:set_state("playlists", { { id = "spotify:playlist:a", uri = "spotify:playlist:a", name = "Morning", owner = "Robin", mine = true, can_edit = true, depth = 0, folder = false } })
	app:set_state("queue", { item("q1", { queued = true, explicit = true }), item("n1") })
	app:set_state("player", song())
	app:frames(60)
	app:click("#open-queue")
	app:frames(40)
	for _, words in { "Now playing", "Next in queue", "Next from: Morning" } do
		expect(app:has(`#queue >> "{words}"`)).to_be(true)
	end
	expect(app:has('#queue >> "Explicit"')).to_be(true)
	expect(app:state("queue-tab")).to_be("queue")

	app:click("#heard-tab")
	app:frames(40)
	expect(app:has("#queue")).to_be(false)
	expect(app:has("#heard-loading")).to_be(true)
	expect(#sent(app, "home_shown") > 0).to_be(true)
	app:set_state("heard", { item("h1"), item("h2", { liked = true }) })
	app:frames(20)
	expect(app:has("#heard-loading")).to_be(false)
	app:double_click('#heard >> "Song h2, Somebody"')
	expect(sent(app, "play_song")).to_equal { { uri = "spotify:track:h2" } }
	app:hover('#heard >> "Song h1, Somebody"')
	app:frames(10)
	app:click('#heard >> "Add to Liked Songs"')
	expect(sent(app, "like")).to_equal { { uri = "spotify:track:h1", on = true } }
	app:set_state("heard", {})
	app:frames(20)
	expect(app:has('"Nothing played lately"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a right click on a heart asks for playlists and likes nothing", function()
	local app = open()
	app:set_state("queue", { { id = "q1", uri = "spotify:track:9", name = "Queued", artists = "Somebody", duration_ms = 61000, queued = true, liked = true } })
	app:set_state("player", song())
	app:frames(60)
	local function asks(target: string)
		app:right_click(target)
		app:frames(40)
		expect(app:has("#add-to-done")).to_be(true)
		-- No menu came with it.
		expect(app:has("role:menuitem")).to_be(false)
		app:key("Escape")
		app:frames(40)
	end
	asks("#like")
	asks("#like-now")
	-- In a row with a menu of its own.
	app:click("#open-queue")
	app:frames(40)
	app:hover('#queue >> "Queued, Somebody"')
	app:frames(10)
	asks('#queue >> "Queued, Somebody" >> "Remove from Liked Songs"')
	expect(#sent(app, "like")).to_be(0)
	app:click("#like")
	expect(sent(app, "like")).to_equal { { uri = "spotify:track:1", on = true } }
	expect(app:error()).to_be_nil()
end)

test("every slider's parts lie in it, on glass", function()
	local app: any = mount("test_glass.luau")
	app:resize(800, 900)
	app:frames(20)
	local function place(target: string): (number, number, number, number)
		local x, y, w, h = app:tree(target):split("\n")[1]:match(" (%-?%d+),(%-?%d+) (%d+)x(%d+)")
		return tonumber(x) :: number, tonumber(y) :: number, tonumber(w) :: number, tonumber(h) :: number
	end
	for _, id in { "slider", "bar", "fader", "switch", "color-hue", "color-strength", "color-light" } do
		local x, y, w, h = place(if id == "switch" then "#switch" else `role:slider #{id}`)
		local a, b, c, d = place(`#{id}-track`)
		if c == 0 or a < x - 1 or b < y - 1 or a + c > x + w + 1 or b + d > y + h + 1 then
			error(`{id} at {x},{y} {w}x{h} has its track at {a},{b} {c}x{d}`)
		end
	end
	expect(app:error()).to_be_nil()
end)

test("the full screen and mini players have the volume too", function()
	local app = open()
	app:set_state("player", song())
	app:frames(30)
	app:click("#open-full")
	app:frames(60)
	expect(app:tree("#full-volume")).to_contain("50%")
	app:click("#full-mute")
	expect(sent(app, "volume")).to_equal { { value = 0 } }
	app:key("Escape")
	app:set_state("mini", true)
	app:frames(30)
	local mini = app:window("mini")
	mini:resize(320, 420)
	app:frames(30)
	mini:click("#mini-mute")
	expect(#sent(app, "volume")).to_be(2)
	-- Lower there is no room for it, but still for the heart.
	mini:resize(340, 148)
	app:frames(30)
	expect(mini:has("#mini-volume")).to_be(false)
	mini:click("#like-mini")
	expect(#sent(app, "like")).to_be(1)
	expect(app:error()).to_be_nil()
end)
