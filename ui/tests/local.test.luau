-- Local Files: the entry in the library, the page, importing, and what
-- changes the account only once it was asked twice.

local LOCAL = "spotify:local-files"

local function with(of: any, changes: any?): any
	local out: any = table.clone(of)
	for key, value in (changes or {}) :: any do
		out[key] = if value == "nil" then nil else value
	end
	return out
end

local function files(changes: any?): any
	return with({
		folder = "/Users/robin/Music",
		reading = false,
		here = true,
		files = 2,
		imported = 1,
		skipped = 0,
		only = "all",
		hours = { used = 3, total = 100 },
		importing = {},
	}, changes)
end

local function row(i: number, changes: any?): any
	return with({
		id = `r{i}`,
		position = i - 1,
		loaded = true,
		uri = `spotify:local:Somebody:Tapes:Song+{i}:61`,
		name = `Song {i}`,
		artists = "Somebody",
		album = "Tapes",
		duration_ms = 61000,
		playable = true,
		mac = true,
	}, changes)
end

local ROWS = {
	row(1),
	row(2, { uri = "spotify:episode:two", account = true }),
	row(3, { uri = "spotify:episode:three", account = true, mac = "nil" }),
	row(4, { uri = "spotify:episode:four", account = true, mac = "nil", playable = false }),
}

local function page(changes: any?): any
	return with({
		uri = LOCAL,
		kind = "local",
		title = "Local Files",
		owner = "Robin",
		total = #ROWS,
		loading = false,
		filter = "",
		sort = "added",
		descending = true,
	}, changes)
end

local function open(state: any?, rows: { any }?, at: string?): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 900)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("local", state)
	app:set_state("nav", { back = true, forward = false, uri = at or LOCAL })
	app:set_state("page", page { total = #(rows or ROWS) })
	app:set_state("rows", rows or ROWS)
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

test("the library has Local Files once there are any", function()
	local app = open(files { here = false }, nil, "spotify:home")
	expect(app:has("#sidebar >> .local-cover")).to_be(false)
	app:set_state("local", files())
	app:frames(30)
	expect(app:has("#sidebar >> .local-cover")).to_be(true)
	app:click('#sidebar >> "Local Files"')
	expect(sent(app, "open")[1].uri).to_be(LOCAL)
	expect(app:error()).to_be_nil()
end)

test("its page has the songs, the hours, and plays a row", function()
	local app = open(files())
	expect(app:has("#page >> .local-cover")).to_be(true)
	expect(app:text("#local-hours")).to_be("3 of 100 hr imported")
	expect(app:has('#songs >> "Song 1"')).to_be(true)
	-- One that Spotify still works on says so.
	expect(app:has('#songs row 4 >> "Processing"')).to_be(true)
	expect(app:has('#songs row 3 >> "Processing"')).to_be(false)
	app:double_click("#songs row 1")
	expect(sent(app, "play_row")[1].id).to_be("r1")
	expect(app:error()).to_be_nil()
end)

test("nothing about importing shows where Spotify does not offer it", function()
	local app = open(files { hours = "nil", imported = 0, refused = "Spotify doesn't offer importing files to this account yet" }, { ROWS[1] })
	expect(app:has("#local-import")).to_be(false)
	expect(app:has("#local-hours")).to_be(false)
	expect(app:has("#local-only")).to_be(false)
	expect(app:has(`#local-refused >> "Spotify doesn't offer importing files to this account yet."`)).to_be(true)
	expect(app:has('#songs >> "Song 1"')).to_be(true)
	app:click("#local-folder")
	expect(sent(app, "local_files")[1].on).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the page without songs asks for the folder", function()
	local app = open(files { folder = "nil", here = false, files = 0, imported = 0, hours = "nil" }, {})
	expect(app:has('"Your own music goes here"')).to_be(true)
	app:click("#local-choose")
	expect(sent(app, "local_files")[1].on).to_be(true)
	app:set_state("local", files { files = 0, imported = 0, here = false })
	app:frames(40)
	expect(app:has('"No music in this folder"')).to_be(true)
	app:set_state("local", files { files = 0, imported = 0, here = false, reading = true })
	app:frames(40)
	expect(app:has('"Reading your folder…"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the chips pick one kind of file", function()
	local app = open(files())
	app:click("#local-only-account")
	expect(sent(app, "local_only")[1].only).to_be("account")
	app:set_state("local", files { files = 2, imported = 0 })
	app:frames(30)
	expect(app:has("#local-only")).to_be(false)
	-- One that is chosen can be left again, whatever there is.
	app:set_state("local", files { files = 2, imported = 0, only = "account" })
	app:frames(30)
	expect(app:has("#local-only")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("picked files are sent once, with what was changed", function()
	local app = open(files())
	app:write_file("One.mp3", "x")
	app:write_file("Two.mp3", "x")
	app:pick { "One.mp3", "Two.mp3" }
	app:click("#local-import")
	app:frames(20)
	expect(#sent(app, "local_pick")[1].paths).to_be(2)
	expect(#sent(app, "local_import")).to_be(0)

	app:set_state("local", files { picked = { reading = true, files = {}, left_ms = 3600000 } })
	app:frames(30)
	expect(app:has('"Reading the files…"')).to_be(true)
	app:set_state("local", files {
		picked = {
			reading = false,
			left_ms = 3600000,
			left_out = "1 file can't be imported",
			files = {
				{ id = "a", title = "One", artists = "Robin", duration_ms = 60000 },
				{ id = "b", title = "Two", duration_ms = 60000 },
				{ id = "c", title = "Three", duration_ms = 60000 },
			},
		},
	})
	app:frames(40)
	expect(app:has(`"1 file can't be imported."`)).to_be(true)
	app:click("#import-leave-b")
	app:frames(20)
	expect(app:has("#import-title-b")).to_be(false)
	app:fill("#import-title-a", "  First one ")
	app:click("#import-more-a")
	app:frames(20)
	app:click("#import-explicit-a")
	app:click("#dialog-import")
	app:frames(5)
	local all = sent(app, "local_import")
	expect(#all).to_be(1)
	expect(#all[1].files).to_be(2)
	expect(all[1].files[1].title).to_be("First one")
	expect(all[1].files[1].explicit).to_be(true)
	expect(all[1].files[2].id).to_be("c")
	expect(all[1].files[2].title).to_be("Three")
	expect(app:error()).to_be_nil()
end)

test("more hours than are left can't be sent, and nothing without a title", function()
	local app = open(files {
		picked = {
			reading = false,
			left_ms = 120000,
			files = { { id = "a", title = "One", duration_ms = 100000 }, { id = "b", title = "Two", duration_ms = 100000 } },
		},
	})
	app:click("#dialog-import")
	expect(#sent(app, "local_import")).to_be(0)
	expect(app:has('"That is 3 min. You have 2 min left."')).to_be(true)
	app:click("#import-leave-b")
	app:frames(20)
	app:fill("#import-title-a", "  ")
	app:frames(5)
	app:click("#dialog-import")
	expect(#sent(app, "local_import")).to_be(0)
	app:click("#dialog-cancel")
	expect(#sent(app, "local_pick_close")).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("a file on its way can be stopped, tried again and forgotten", function()
	local app = open(files {
		importing = {
			{ id = "1", title = "Sending", status = "sending", share = 0.4 },
			{ id = "2", title = "Lost", status = "failed", share = 0, error = "Spotify could not be reached.", again = true },
			{ id = "3", title = "Refused", status = "failed", share = 0, error = "Spotify does not allow this file." },
			{ id = "4", title = "Almost", status = "processing", share = 1 },
		},
	})
	expect(app:has('"Sending, 40%"')).to_be(true)
	app:click("#importing-stop-1")
	expect(sent(app, "local_stop")[1].id).to_be("1")
	app:click("#importing-again-2")
	expect(sent(app, "local_again")[1].id).to_be("2")
	expect(app:has("#importing-again-3")).to_be(false)
	app:click("#importing-stop-3")
	expect(sent(app, "local_forget")[1].id).to_be("3")
	expect(app:has("#importing-stop-4")).to_be(false)
	expect(app:error()).to_be_nil()
end)

test("removing asks first, by the menu and by the key", function()
	local app = open(files())
	app:right_click("#songs row 2")
	app:frames(20)
	app:click('"Remove from your account"')
	app:frames(20)
	expect(#sent(app, "local_remove")).to_be(0)
	app:click("#dialog-cancel")
	app:frames(30)
	expect(#sent(app, "local_remove")).to_be(0)

	app:click("#songs row 3")
	app:key("backspace")
	app:frames(20)
	app:click("#dialog-remove")
	app:frames(20)
	expect(#sent(app, "local_remove")).to_be(1)
	expect(sent(app, "local_remove")[1].uri).to_be("spotify:episode:three")
	-- A file that is only on this Mac is never touched.
	expect(app:state("local-removing")).to_be_nil()
	app:click("#songs row 1")
	app:key("backspace")
	app:frames(20)
	expect(app:state("local-removing")).to_be_nil()
	expect(app:error()).to_be_nil()
end)

test("a file on this Mac has no link and no heart, and a new one can't be shared", function()
	local app = open(files())
	app:right_click("#songs row 1")
	app:frames(20)
	expect(app:has('"Add to queue"')).to_be(true)
	for _, line in { "Copy link", "Start radio", "Add to Liked Songs", "Share", "Remove from your account" } do
		expect(`{line} {app:has(`role:menuitem "{line}"`)}`).to_be(`{line} false`)
	end
	app:key("escape")
	app:frames(20)
	app:right_click("#songs row 4")
	app:frames(20)
	expect(app:has('"Share"')).to_be(false)
	expect(app:has('"Remove from your account"')).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a file is shared by a press, and access is taken back by one", function()
	local app = open(files())
	app:right_click("#songs row 2")
	app:frames(20)
	app:click('"Share"')
	expect(#sent(app, "local_share")).to_be(1)
	expect(sent(app, "local_share")[1].uri).to_be("spotify:episode:two")
	app:frames(20)
	app:right_click("#songs row 2")
	app:frames(20)
	app:click('"People and access"')
	expect(sent(app, "local_people")[1].uri).to_be("spotify:episode:two")
	local people = { uri = "spotify:episode:two", name = "Song 2", loading = true, items = {} }
	app:set_state("local", files { people = people })
	app:frames(30)
	expect(#sent(app, "local_take_back")).to_be(0)
	app:set_state("local", files {
		people = with(people, { loading = false, most = 10, items = { { id = "ada", name = "Ada Moreau", pending = false }, { id = "kw", name = "Kwame", pending = true } } }),
	})
	app:frames(30)
	expect(app:has('"Up to 10 people with a link can play “Song 2”."')).to_be(true)
	app:click("#local-take-back-ada")
	expect(#sent(app, "local_take_back")).to_be(1)
	expect(sent(app, "local_take_back")[1].id).to_be("ada")
	app:click("#dialog-cancel")
	expect(sent(app, "local_people")[2]).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the plus has a way to import, where Spotify offers it", function()
	local app = open(files(), nil, "spotify:home")
	app:click("#new-playlist")
	app:frames(20)
	expect(app:has('"Import to your library"')).to_be(true)
	-- A folder is another thing to make, so there is still a menu.
	app:set_state("local", files { hours = "nil" })
	app:set_state("account", { folders = true })
	app:key("escape")
	app:frames(20)
	app:click("#new-playlist")
	app:frames(20)
	expect(app:has('role:menuitem "Import to your library"')).to_be(false)
	app:click('role:menuitem "Local Files"')
	expect(sent(app, "open")[1].uri).to_be(LOCAL)
	expect(app:error()).to_be_nil()
end)

test("the demo shows it, imports and removes", function()
	local app: any = mount("demo.luau")
	app:resize(1280, 900)
	app:frames(90)
	app:click('#sidebar >> "Local Files"')
	app:frames(90)
	expect(app:has("#local-import")).to_be(true)
	expect(app:has("#importing-i1")).to_be(true)
	local before = app:state("local").imported
	app:scroll("#page", 300)
	app:frames(30)
	app:right_click('#songs >> "Kitchen demo"')
	app:frames(20)
	app:click('"Remove from your account"')
	app:frames(20)
	app:click("#dialog-remove")
	app:frames(30)
	expect(app:state("local").imported).to_be(before - 1)
	expect(app:error()).to_be_nil()
end)
