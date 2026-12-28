-- What the listener does with their account: pins, folders, a Jam and the
-- rest of docs/bridge/account.md.

local function row(i: number): any
	return {
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:track:{i}`,
		name = `Song {i}`,
		artists = "Somebody",
		artist_uri = "spotify:artist:one",
		duration_ms = 61000,
		playable = true,
		liked = false,
	}
end

local function with(base: any, changes: any?): any
	local out = table.clone(base)
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function list(id: string, name: string, depth: number?, others: boolean?): any
	return { id = id, uri = `spotify:playlist:{id}`, name = name, owner = "Robin", mine = not others, can_edit = not others, depth = depth or 0, folder = false }
end

local function folder(id: string, name: string, depth: number?): any
	return { id = `folder:{id}`, uri = "", name = name, mine = false, can_edit = false, depth = depth or 0, folder = true }
end

local SIDE = { list("a", "Morning"), folder("f", "Seasons"), list("b", "Winter", 1), list("c", "Summer", 1), list("d", "Attic", 0, true), list("e", "Evening") }
local ACCOUNT = { pins = {}, hidden_artists = {}, left_out = {}, finished = {}, folders = true, jam = true, prompted = true }

local function open(account: any?): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", SIDE)
	app:set_state("account", with(ACCOUNT, account))
	app:set_state("blend", { pending = false })
	app:set_state("prompted", { ideas = {}, making = false })
	app:set_state("nav", { back = false, forward = false, uri = "spotify:home" })
	app:frames(60)
	return app
end

local function show(app: any, kind: string, changes: any?, count: number?)
	local rows = {}
	for i = 1, count or 3 do
		rows[i] = row(i)
	end
	local uri = `spotify:{kind}:a`
	app:set_state("nav", { back = true, forward = false, uri = uri })
	app:set_state("page", with({
		uri = uri,
		kind = kind,
		title = "Morning",
		total = #rows,
		loading = false,
		mine = kind == "playlist",
		can_edit = kind == "playlist",
		filter = "",
		sort = "custom",
		descending = false,
	}, changes))
	app:set_state("rows", rows)
	app:frames(60)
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

local function menu(app: any, on: string, item: string)
	app:right_click(on)
	app:frames(20)
	app:click(item)
	app:frames(40)
end

-- Whether `a` stands above `b` in the sidebar.
local function above(app: any, a: string, b: string): boolean
	local tree: string = app:tree("#playlists")
	local first, second = tree:find(a, 1, true), tree:find(b, 1, true)
	return first ~= nil and second ~= nil and (first :: number) < (second :: number)
end

test("without an account nothing of it is drawn", function()
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("playlists", SIDE)
	app:set_state("player", { uri = "spotify:track:1", name = "Song 1", artists = "Somebody", duration_ms = 61000, playing = true, waiting = false, shuffling = "off", smart = false, ["repeat"] = "off", liked = false, volume = 0.5 })
	show(app, "playlist")
	for _, id in { "#open-jam", "#invite", "#rating", "#prompt", "#suggested" } do
		expect(app:has(id)).to_be(false)
	end
	app:right_click('#playlists >> "Morning"')
	app:frames(20)
	expect(app:has('"Pin playlist"')).to_be(false)
	expect(app:has('"Move to folder"')).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("what is pinned stands on top, and a playlist in a folder takes no pin", function()
	local app = open()
	expect(above(app, "Morning", "Evening")).to_be(true)
	menu(app, '#playlists >> "Evening"', '"Pin playlist"')
	expect(sent(app, "pin")[1].uri).to_be("spotify:playlist:e")
	expect(sent(app, "pin")[1].on).to_be(true)
	app:set_state("account", with(ACCOUNT, { pins = { "folder:f", "spotify:playlist:e" } }))
	app:frames(40)
	expect(above(app, "Seasons", "Evening")).to_be(true)
	expect(above(app, "Winter", "Evening")).to_be(true)
	expect(above(app, "Evening", "Liked Songs")).to_be(true)
	expect(above(app, "Liked Songs", "Morning")).to_be(true)
	menu(app, '#playlists >> "Seasons"', '"Unpin folder"')
	expect(sent(app, "pin")[2].uri).to_be("folder:f")
	expect(sent(app, "pin")[2].on).to_be(false)
	app = open()
	app:right_click('#playlists >> "Winter"')
	app:frames(20)
	expect(app:has('"Move to folder"')).to_be(true)
	expect(app:has('"Pin playlist"')).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("a pin's line names what it pins, as Spotify's does", function()
	local app = open()
	local NAMES = { playlist = "playlist", album = "album", artist = "artist", show = "podcast" }
	for kind, name in NAMES :: { [string]: string } do
		show(app, kind)
		app:set_state("account", with(ACCOUNT, { pins = {} }))
		menu(app, "#page-title", `"Pin {name}"`)
		local sends = sent(app, "pin")
		expect(sends[#sends]).to_equal { uri = `spotify:{kind}:a`, on = true }
		app:set_state("account", with(ACCOUNT, { pins = { `spotify:{kind}:a` } }))
		menu(app, "#page-title", `"Unpin {name}"`)
		sends = sent(app, "pin")
		expect(sends[#sends]).to_equal { uri = `spotify:{kind}:a`, on = false }
	end
	app:set_state("account", with(ACCOUNT, { pins = {} }))
	menu(app, '#playlists >> "Liked Songs"', '"Pin playlist"')
	expect(app:error()).to_be_nil()
end)

test("a folder is made, renamed, and deleted once that is confirmed", function()
	local app = open()
	app:click("#new-playlist")
	app:frames(30)
	app:click('"New folder"')
	app:frames(40)
	app:type("#folder-name", " Trips ")
	app:frames(10)
	app:key("Enter")
	app:frames(40)
	expect(sent(app, "folder_new")[1].name).to_be("Trips")
	menu(app, '#playlists >> "Seasons"', '"Rename"')
	app:fill("#folder-name", "Weather")
	app:frames(10)
	app:click("#dialog-save")
	app:frames(40)
	expect(sent(app, "folder_rename")[1].id).to_be("folder:f")
	expect(sent(app, "folder_rename")[1].name).to_be("Weather")
	menu(app, '#playlists >> "Seasons"', '"Delete folder"')
	expect(#sent(app, "folder_delete")).to_be(0)
	app:click("#dialog-delete")
	expect(sent(app, "folder_delete")[1].id).to_be("folder:f")
	expect(app:error()).to_be_nil()
end)

test("the sidebar is put in order by hand", function()
	local app = open()
	-- Only the playlists have an order made by hand, and only it is changed.
	app:drag('#playlists >> "Evening"', '#playlists >> "Morning"')
	app:frames(30)
	expect(#sent(app, "sidebar_move")).to_be(0)
	app:click("#kind-playlists")
	app:set_state("library-orders", { playlists = "custom" })
	app:frames(30)
	app:drag('#playlists >> "Evening"', '#playlists >> "Morning"')
	app:frames(30)
	local first = sent(app, "sidebar_move")[1]
	expect(first.id).to_be("e")
	app:drag('#playlists >> "Attic"', '#playlists >> "Seasons"')
	app:frames(30)
	local second = sent(app, "sidebar_move")[2]
	expect(second.id).to_be("d")
	expect(second.into).to_be("folder:f")
	-- A folder does not go into itself.
	app:drag('#playlists >> "Seasons"', '#playlists >> "Winter"')
	app:frames(30)
	expect(#sent(app, "sidebar_move")).to_be(2)
	-- Sorted another way there is no order to change.
	app:set_state("account", with(ACCOUNT, { folders = false }))
	app:frames(30)
	app:drag('#playlists >> "Evening"', '#playlists >> "Morning"')
	app:frames(30)
	expect(#sent(app, "sidebar_move")).to_be(2)
	expect(app:error()).to_be_nil()
end)

test("a double click in the sidebar plays, and By you leaves one's own", function()
	local app = open()
	app:double_click('#playlists >> "Attic"')
	expect(sent(app, "open")[1].uri).to_be("spotify:playlist:d")
	expect(#sent(app, "play_uri")).to_be(1)
	expect(sent(app, "play_uri")[1].uri).to_be("spotify:playlist:d")
	app:click("#kind-playlists")
	app:frames(40)
	app:click("#kind-by-you")
	app:frames(40)
	expect(app:has('#playlists >> "Attic"')).to_be(false)
	expect(app:has('#playlists >> "Winter"')).to_be(true)
	app:click("#kind-by-you")
	app:frames(40)
	expect(app:has('#playlists >> "Attic"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a playlist can be made public as it is made", function()
	local app = open({ folders = false, jam = false, prompted = false })
	app:set_state("blend", nil)
	app:frames(20)
	app:click("#new-playlist")
	app:frames(40)
	app:type("#playlist-name", "Porch")
	app:click("#playlist-public")
	app:frames(10)
	app:click("#dialog-save")
	app:frames(40)
	expect(sent(app, "playlist_new")).to_equal { { name = "Porch", public = true } }
	expect(#sent(app, "playlist_edit")).to_be(0)
	-- Left alone it is private, as Spotify makes them.
	app:click("#new-playlist")
	app:frames(40)
	app:type("#playlist-name", "Cellar")
	app:click("#dialog-save")
	app:frames(40)
	expect(sent(app, "playlist_new")[2]).to_equal { name = "Cellar" }
	expect(app:error()).to_be_nil()
end)

test("Edit details changes who can see a playlist, and only then", function()
	local app = open()
	show(app, "playlist", { public = true })
	local function edit()
		app:click("#more")
		app:frames(20)
		app:click('"Edit details"')
		app:frames(40)
	end
	edit()
	expect(app:tree("#playlist-public")).to_contain("checked")
	app:click("#dialog-save")
	app:frames(40)
	expect(#sent(app, "playlist_edit")).to_be(0)
	edit()
	app:click("#playlist-public")
	app:click("#dialog-save")
	app:frames(40)
	expect(sent(app, "playlist_edit")).to_equal { { uri = "spotify:playlist:a", public = false } }
	-- Nothing is offered while it is not known.
	show(app, "playlist")
	edit()
	expect(app:has("#dialog-save")).to_be(true)
	expect(app:has("#playlist-public")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("an album leads to its artist before its songs are there", function()
	local app = open()
	show(app, "album", { owner = "Somebody", artist_uri = "spotify:artist:two" })
	app:click("#page-owner")
	expect(sent(app, "open")[1].uri).to_be("spotify:artist:two")
	show(app, "album", { owner = "Somebody" })
	app:click("#page-owner")
	expect(#sent(app, "open")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("an artist is hidden and shown again", function()
	local app = open()
	show(app, "playlist")
	menu(app, '#songs >> "Song 2"', "\"Don't play this artist\"")
	expect(sent(app, "hide_artist")[1].uri).to_be("spotify:artist:one")
	expect(sent(app, "hide_artist")[1].on).to_be(true)
	app:set_state("account", with(ACCOUNT, { hidden_artists = { "spotify:artist:one" } }))
	menu(app, '#songs >> "Song 2"', '"Play this artist again"')
	expect(sent(app, "hide_artist")[2].on).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("suggested songs are asked for at the end of one's own playlist, once", function()
	local app = open()
	show(app, "playlist", nil, 200)
	expect(#sent(app, "suggested_shown")).to_be(0)
	app:scroll("#page", 90000)
	app:frames(60)
	expect(#sent(app, "suggested_shown")).to_be(1)
	app:set_state("suggested", { uri = "spotify:playlist:a", loading = false, songs = { with(row(900), { name = "New here" }) } })
	app:frames(40)
	app:scroll("#page", 90000)
	app:frames(60)
	app:click('#suggested >> "Add"')
	expect(sent(app, "suggested_add")[1].uri).to_be("spotify:track:900")
	app:click("#suggested-refresh")
	expect(#sent(app, "suggested_refresh")).to_be(1)
	expect(#sent(app, "suggested_shown")).to_be(1)
	show(app, "playlist", { mine = false, uri = "spotify:playlist:d" })
	expect(#sent(app, "suggested_shown")).to_be(1)
	expect(app:has("#suggested")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("a page's shuffle goes through Smart Shuffle, and a song of it is kept", function()
	local app = open()
	show(app, "playlist")
	expect(app:tree("#shuffle-page")).to_contain("disabled")
	local function stands(mode: string, smart: boolean)
		app:set_state("shuffling", { page = { uri = "spotify:playlist:a", mode = mode, smart = smart } })
		app:frames(20)
	end
	stands("off", true)
	expect(app:tree("#shuffle-page")).to_contain("Turn on shuffle")
	app:click("#shuffle-page")
	expect(sent(app, "shuffle_step")).to_equal { { uri = "spotify:playlist:a" } }
	stands("on", false)
	expect(app:tree("#shuffle-page")).to_contain("Turn off shuffle")
	stands("on", true)
	expect(app:tree("#shuffle-page")).to_contain("Turn on Smart Shuffle")
	stands("smart", true)
	expect(app:tree("#shuffle-page")).to_contain("Turn off Smart Shuffle")
	expect(app:has("#smart-shuffle")).to_be(false)
	app:set_state("player", { uri = "spotify:track:77", context = "spotify:playlist:a", name = "Mixed in", artists = "Somebody", duration_ms = 61000, playing = true, waiting = false, shuffling = "smart", smart = true, ["repeat"] = "off", liked = false, volume = 0.5 })
	app:set_state("mixed", { "spotify:track:77" })
	app:frames(60)
	app:click('#player >> "Added by Smart Shuffle. Press to keep it."')
	app:frames(20)
	expect(sent(app, "playlist_add")[1].uri).to_be("spotify:playlist:a")
	expect(sent(app, "playlist_add")[1].uris[1]).to_be("spotify:track:77")
	expect(app:has('#player >> "Added by Smart Shuffle. Press to keep it."')).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("an invitation is made with a press, and a pasted one is joined", function()
	local app = open()
	show(app, "playlist")
	app:set_state("sharing", { uri = "spotify:playlist:a", pending = false })
	app:frames(20)
	app:click("#invite")
	app:frames(40)
	expect(#sent(app, "playlist_invite")).to_be(0)
	app:click("#invite-make")
	expect(#sent(app, "playlist_invite")).to_be(1)
	app:set_state("sharing", { uri = "spotify:playlist:a", pending = false, link = "https://open.spotify.com/playlist/a?pt=1" })
	app:frames(20)
	expect(app:has('~"The link is copied."')).to_be(true)
	app:key("Escape")
	app:frames(40)
	app:click("#new-playlist")
	app:frames(30)
	app:click('"Join with a link"')
	app:frames(40)
	app:fill("#join-link", "https://example.com/playlist/a?pt=1")
	app:frames(10)
	expect(app:tree("#join-go")).to_contain("disabled")
	app:fill("#join-link", "https://open.spotify.com/playlist/z?pt=abc")
	app:frames(10)
	app:click("#join-go")
	expect(sent(app, "playlist_join")[1].link).to_be("https://open.spotify.com/playlist/z?pt=abc")
	expect(app:error()).to_be_nil()
end)

test("a Jam is started, its people shown, and ended once that is confirmed", function()
	local app = open()
	app:set_state("player", { uri = "spotify:track:1", name = "Song 1", artists = "Somebody", duration_ms = 61000, playing = true, waiting = false, shuffling = "off", smart = false, ["repeat"] = "off", liked = false, volume = 0.5 })
	app:frames(60)
	app:click("#open-jam")
	app:frames(40)
	app:click("#jam-start")
	expect(#sent(app, "jam_start")).to_be(1)
	app:set_state("jam", {
		host = true,
		pending = false,
		people = { { id = "me", name = "Robin", me = true, host = true }, { id = "n", name = "Noor", me = false, host = false } },
		link = "https://open.spotify.com/socialsession/x",
		qr = { size = 21, runs = { { x = 0, y = 0, w = 7 } } },
		here = true,
		queue_only = false,
		guest_volume = true,
		can_remove = true,
	})
	app:frames(40)
	expect(app:has("#jam-code")).to_be(true)
	expect(app:has("#jam-remove-me")).to_be(false)
	app:click("#jam-remove-n")
	expect(sent(app, "jam_remove")[1].id).to_be("n")
	app:click("#jam-queue-only")
	expect(sent(app, "jam_queue_only")[1].on).to_be(true)
	app:click("#jam-leave")
	app:frames(40)
	expect(#sent(app, "jam_leave")).to_be(0)
	app:click("#jam-end")
	expect(#sent(app, "jam_leave")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("a Blend is looked at before it is joined", function()
	local app = open()
	app:click("#new-playlist")
	app:frames(30)
	app:click('"Join with a link"')
	app:frames(40)
	app:fill("#join-link", "https://open.spotify.com/blend/invitation/abc")
	app:frames(10)
	app:click("#join-go")
	app:frames(40)
	expect(sent(app, "blend_look")[1].link).to_be("https://open.spotify.com/blend/invitation/abc")
	expect(#sent(app, "blend_join")).to_be(0)
	app:set_state("blend", { pending = false, invitation = { title = "Blend with Noor", people = { { name = "Noor" } }, can_join = true } })
	app:frames(40)
	expect(app:has('"Blend with Noor"')).to_be(true)
	app:click("#blend-join")
	expect(#sent(app, "blend_join")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("a podcast is rated with one press on Rate", function()
	local app = open()
	show(app, "show")
	app:set_state("rating", { uri = "spotify:show:a", average = 4.6, total = 1200, can_rate = true, pending = false })
	app:frames(20)
	app:click("#rating")
	app:frames(40)
	app:click("#star-4")
	expect(#sent(app, "rate")).to_be(0)
	app:click("#rate-send")
	expect(sent(app, "rate")[1].stars).to_be(4)
	expect(app:error()).to_be_nil()
end)

test("a comment is posted after the rules and a last question", function()
	local app = open()
	show(app, "show")
	app:set_state("rows", { with(row(1), { uri = "spotify:episode:1" }) })
	app:frames(30)
	menu(app, '#songs >> "Song 1"', '"Comments"')
	expect(sent(app, "comments_shown")[1].uri).to_be("spotify:episode:1")
	local function said(id: string, changes: any?): any
		return with({ id = id, text = `Words {id}`, name = "Noor", mine = false, pinned = false, waiting = false, sensitive = false, likes = 0, replies = 0 }, changes)
	end
	local state = { uri = "spotify:episode:1", loading = false, total = 2, items = { said("x", { sensitive = true }), said("y", { mine = true }) }, more = false, can_comment = true, can_reply = true, sending = false }
	app:set_state("comments", state)
	app:frames(40)
	expect(app:has('#comments >> "Words y"')).to_be(true)
	expect(app:has('#comments >> "Words x"')).to_be(false)
	-- In a low window the comments scroll, and what one writes with stays.
	app:resize(860, 480)
	app:frames(40)
	expect(app:has("#comment-send")).to_be(true)
	app:resize(1280, 820)
	app:frames(40)
	app:click('#comments >> "Show"')
	app:frames(20)
	expect(app:has('#comments >> "Words x"')).to_be(true)
	expect(app:has("#delete-x")).to_be(false)
	app:type("#comment-text", "Lovely")
	app:frames(10)
	app:click("#comment-send")
	app:frames(30)
	expect(app:has("#comment-rules")).to_be(true)
	expect(#sent(app, "comment_add")).to_be(0)
	app:click("#comment-post")
	expect(sent(app, "comment_add")[1].text).to_be("Lovely")
	app:click("#delete-y")
	app:frames(20)
	expect(#sent(app, "comment_delete")).to_be(0)
	app:click("#comment-delete-yes")
	expect(sent(app, "comment_delete")[1].id).to_be("y")
	app:click("#comments-close")
	app:frames(40)
	expect(#sent(app, "comments_shown")).to_be(2)
	expect(app:error()).to_be_nil()
end)

test("a playlist is made from words, and its words are changed", function()
	local app = open()
	app:click("#new-playlist")
	app:frames(30)
	app:click('"Playlist from words"')
	app:frames(40)
	expect(#sent(app, "prompted_shown")).to_be(1)
	app:set_state("prompted", { ideas = { { id = "1", text = "Rain" } }, making = false })
	app:frames(20)
	app:click("#idea-1")
	app:click("#prompted-week")
	app:frames(10)
	app:click("#prompted-make")
	expect(sent(app, "prompted_make")[1].text).to_be("Rain")
	expect(sent(app, "prompted_make")[1].every).to_be("week")
	app:set_state("prompted", { ideas = {}, making = true })
	app:frames(20)
	app:set_state("prompted", { ideas = {}, making = false, open = { uri = "spotify:playlist:a", prompt = "Rain", pending = false } })
	show(app, "playlist")
	app:click("#prompt")
	app:frames(40)
	app:click("#prompted-refresh")
	expect(#sent(app, "prompted_refresh")).to_be(1)
	app:fill("#prompted-text", "Snow")
	app:frames(20)
	app:click("#prompted-save")
	expect(sent(app, "prompted_edit")[1].text).to_be("Snow")
	expect(app:error()).to_be_nil()
end)

test("Command-R reads the page again", function()
	local app = open()
	show(app, "playlist")
	app:command("refresh")
	expect(#sent(app, "refresh_page")).to_be(1)
	app:set_state("page", nil)
	app:set_state("nav", { back = true, forward = false, uri = "spotify:home" })
	app:frames(40)
	app:command("refresh")
	expect(#sent(app, "refresh_page")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("the demo's account does what is pressed", function()
	local app: any = mount("demo.luau")
	app:resize(1280, 820)
	app:frames(60)
	app:click("#kind-playlists")
	app:frames(60)
	app:scroll("#library-scroll", 500)
	app:frames(20)
	app:click('#playlists >> ~"Someday"')
	app:frames(150)
	expect(app:has("#suggested")).to_be(true)
	app:scroll("#page", 9000)
	app:frames(30)
	app:click('#suggested >> "Add"[1]')
	app:frames(60)
	expect(#app:state("rows")).to_be(1)
	expect(#app:state("suggested").songs).to_be(9)
	expect(app:error()).to_be_nil()
end)
