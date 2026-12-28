-- DJ from the press to its first song.

local DJ = "spotify:playlist:37i9dQZF1EYkqdzj48dyYq"

local function player(changes: any): any
	local out: any = {
		uri = "spotify:track:1",
		context = DJ,
		name = "Song 1",
		artists = "Somebody",
		duration_ms = 61000,
		playing = true,
		waiting = false,
		shuffle = false,
		["repeat"] = "off",
		liked = false,
		volume = 0.5,
		is_dj = true,
	}
	for key, value in changes do
		out[key] = value
	end
	return out
end

local function open(): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("page", {
		uri = DJ,
		kind = "playlist",
		title = "DJ",
		is_dj = true,
		total = 0,
		duration_ms = 0,
		loading = false,
		filter = "",
		sort = "custom",
		descending = false,
	})
	app:frames(60)
	return app
end

test("a press shows DJ at once, with nothing on before", function()
	local app = open()
	-- What the app sends while there is no song at all.
	app:set_state("player", player { uri = DJ, name = "DJ", artists = "", duration_ms = 0, dj_asked = true })
	app:frames(40)
	expect(app:text("#dj")).to_be("DJ")
	expect(app:text("#dj-hint")).to_be("DJ is picking your music")
	expect(app:has("#dj-next")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the old song gives way to DJ, then to the voice, then to the new song", function()
	local app = open()
	app:set_state("player", player { dj_asked = true })
	app:frames(40)
	expect(app:text("#dj")).to_be("DJ")
	expect(app:text("#dj-said")).to_be("Picking your music")
	app:set_state("player", player { name = "Song 2", uri = "spotify:track:2", dj = "" })
	app:frames(40)
	expect(app:text("#dj")).to_be("The DJ is talking")
	expect(app:has("#dj-talks")).to_be(true)
	app:set_state("player", player { name = "Song 2", uri = "spotify:track:2" })
	app:frames(40)
	expect(app:has("#dj")).to_be(false)
	expect(app:text("#dj-hint")).to_contain("Let DJ pick something else")
	expect(app:error()).to_be_nil()
end)
