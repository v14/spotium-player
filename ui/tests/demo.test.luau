-- The invented data, played through as a person would.

test("the demo opens a playlist, tunes it and plays it", function()
	local app: any = mount("demo.luau")
	expect(app:wait('#songs row 1', { timeout_ms = 3000 })).to_be(true)
	expect(app:has("#header-picture")).to_be(true)
	app:frames(30)
	app:click("#chip-calm")
	app:frames(20)
	expect(app:state("chips").pending).to_be("calm")
	app:frames(80)
	expect(app:state("chips").pending).to_be_nil()
	expect(app:state("chips").selected).to_be("calm")
	app:click("#play-page")
	app:frames(60)
	expect(app:state("player").playing).to_be(true)
	expect(app:state("position").running).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the 10,000 songs load where the scroll stops", function()
	local app: any = mount("demo.luau")
	app:frames(60)
	app:scroll("#library-scroll", 600)
	app:frames(30)
	app:click("#playlists >> ~\"Everything, ever\"")
	app:frames(90)
	expect(#app:state("rows")).to_be(10000)
	for _ = 1, 30 do
		app:scroll("#page", 9000)
		app:frames(1)
	end
	app:frames(120)
	local rows = app:state("rows")
	expect(rows[1].loaded).to_be(true)
	expect(rows[2500].loaded).to_be(false)
	local built = 0
	for i = 4900, 5100 do
		built += if rows[i].loaded then 1 else 0
	end
	expect(built > 90).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("DJ shows from the press on, and takes a moment to pick", function()
	local app: any = mount("demo.luau")
	app:frames(60)
	for _ = 1, 10 do
		if app:has("#playlists >> ~\"Your DJ\"") then
			break
		end
		app:scroll("#library-scroll", 300)
		app:frames(20)
	end
	-- It is there a little before it is in view.
	app:scroll("#library-scroll", 300)
	app:frames(20)
	app:click("#playlists >> ~\"Your DJ\"")
	app:frames(20)
	expect(app:state("player").dj_asked).to_be(true)
	expect(app:text("#dj")).to_be("DJ")
	app:frames(60)
	expect(app:state("player").is_dj).to_be(true)
	expect(app:state("player").dj_asked).to_be_nil()
	app:click("#dj-next")
	app:frames(5)
	expect(app:state("player").dj_asked).to_be(true)
	app:frames(80)
	expect(app:text("#dj")).to_be("The DJ is talking")
	expect(app:error()).to_be_nil()
end)
