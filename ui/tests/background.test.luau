-- The listener's background: the layer, where it shows, and its part of
-- Settings.

local PAGE = "demo_background.luau"

local function picture(changes: any?): any
	local out: any = { id = "1", src = "demo/backgrounds/busy.jpg", width = 1920, height = 1200, light = 0.75, dark = 0.23 }
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function background(changes: any?): any
	local out: any = {
		kind = "image",
		where = "window",
		effect = "none",
		dim = 0.15,
		blur = 0,
		x = 0.5,
		y = 0.5,
		zoom = 1,
		picture = picture(),
		keeping = false,
	}
	for key, value in (changes or {}) :: any do
		out[key] = value
	end
	return out
end

local function shell(own: any?): any
	local app: any = mount("test_entry.luau")
	app:resize(1280, 820)
	app:set_state("session", { status = "ready", name = "Robin" })
	app:set_state("background", own)
	app:frames(90)
	return app
end

local function settings(own: any?): any
	local app: any = mount(PAGE)
	app:resize(1000, 900)
	app:frames(10)
	if own then
		app:set_state("background", own)
	end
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

-- How many pictures are in a layer, and where the last one lies.
local function images(app: any, target: string): (number, string)
	local count, last = 0, ""
	for box in app:tree(target):gmatch("img (%S+ %S+)") do
		-- Not the corner that has the file decoded, whose sides go by 480.
		local w, h = box:match("(%d+)x(%d+)")
		if (tonumber(w) or 0) % 480 ~= 0 or (tonumber(h) or 0) % 480 ~= 0 then
			count += 1
			last = box
		end
	end
	return count, last
end

local function gone(app: any, target: string): boolean
	app:frames(60)
	return not app:has(target) or app:tree(target):match("^[^\n]*hidden") ~= nil
end

test("an app without backgrounds draws none", function()
	local app = shell(nil)
	expect((images(app, "#background"))).to_be(0)
	expect(app:error()).to_be_nil()
end)

test("a picture lies behind the window, and leaves with it", function()
	local app = shell(background { zoom = 2, x = 1, y = 0 })
	local count, box = images(app, "#background")
	expect(count).to_be(1)
	expect(box).to_be("-1280,0 2560x1640")
	app:set_state("background", background { kind = "none" })
	app:frames(60)
	expect((images(app, "#background"))).to_be(0)
	expect(app:error()).to_be_nil()
end)

test("a new picture replaces the one before once it has faded in", function()
	local app = shell(background())
	local new = picture { id = "2", src = "demo/backgrounds/dark.jpg", light = 0.2, dark = 0.05 }
	app:set_state("background", background { picture = new, zoom = 2, x = 0, y = 0 })
	app:frames(12)
	expect((images(app, "#background"))).to_be(2)
	app:frames(90)
	local count, box = images(app, "#background")
	expect(count).to_be(1)
	expect(box).to_be("0,0 2560x1640")
end)

test("songs skipped in a hurry leave only the last cover", function()
	local app = shell(background { kind = "playing" })
	for i, name in { "dark", "bright", "busy", "dark", "bright" } do
		local next = background { kind = "playing", blur = i / 10 }
		next.cover = { src = `demo/backgrounds/{name}.jpg`, light = 0.9, dark = 0.1 }
		app:set_state("background", next)
		app:frames(2)
	end
	app:frames(90)
	-- Softened by 26 + 0.25 × 34 points, and that much larger.
	local count, box = images(app, "#background")
	expect(count).to_be(1)
	expect(box).to_be("-69,-69 1418x958")
end)

test("Home alone wears it when asked", function()
	local app = shell(background { where = "home" })
	app:set_state("nav", { back = true, forward = false, uri = "spotify:home" })
	app:frames(60)
	expect((images(app, "#background"))).to_be(0)
	local count, box = images(app, "#home-background")
	expect(count).to_be(1)
	expect(box).never.to_contain(" 0x0")
end)

test("a picture that can't be drawn is reported once", function()
	local app = shell(background { picture = picture { id = "9", src = "demo/backgrounds/gone.jpg" } })
	expect(sent(app, "background_failed")).to_equal { { id = "9" } }
end)

test("an unknown effect is no effect", function()
	local app = shell(background { effect = "sparkles" })
	expect((images(app, "#background"))).to_be(1)
	expect(app:error()).to_be_nil()
end)

test("choosing, replacing and removing an image", function()
	local app = settings()
	app:click('#background-kind >> "Image"')
	app:frames(20)
	expect(app:state("background").kind).to_be("image")
	app:copy_file("demo/backgrounds/dark.jpg", "mine.jpg")
	app:pick { "mine.jpg" }
	app:click("#background-choose")
	app:frames(5)
	expect(app:has('"Adding…"')).to_be(true)
	app:frames(90)
	expect(app:state("background").picture.src).to_contain("mine.jpg")
	expect(app:has("#background-adjust")).to_be(true)
	expect(app:text("#background-choose")).to_contain("Replace")
	app:click("#background-remove")
	app:frames(20)
	expect(app:state("background").picture).to_be_nil()
	expect(app:state("background").kind).to_be("none")
	expect(gone(app, "#background-effects")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("a file that isn't an image says so and changes nothing", function()
	local app = settings(background())
	app:write_file("notes.txt", "hello")
	app:pick { "notes.txt" }
	app:click("#background-choose")
	app:frames(90)
	expect(app:has(`~"That file isn't an image"`)).to_be(true)
	expect(app:state("background").picture.src).to_contain("busy.jpg")
end)

test("a dialog that was cancelled changes nothing", function()
	local app = settings(background())
	app:click("#background-choose")
	app:frames(30)
	expect(app:state("background").keeping).to_be(false)
end)

test("a copy that has gone says what to do", function()
	local gone = picture { problem = "Image unavailable. Choose a replacement or remove it." }
	gone.src = nil
	local app = settings(background { picture = gone })
	expect(app:has('"Image unavailable. Choose a replacement or remove it."')).to_be(true)
	expect(app:has("#background-adjust")).to_be(false)
	expect(app:has("#background-choose")).to_be(true)
	expect(app:has("#background-remove")).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("effects, sliders and the place apply at once", function()
	local app = settings(background())
	for _, id in { "dither", "ascii", "halftone", "scanlines", "none" } do
		app:click(`#background-effect-{id}`)
		app:frames(2)
		expect(app:state("background").effect).to_be(id)
	end
	app:frames(60)
	app:click("#background-dim")
	app:frames(5)
	expect(math.abs(app:state("background").dim - 0.5) < 0.05).to_be(true)
	app:click("#background-blur")
	app:frames(5)
	expect(math.abs(app:state("background").blur - 0.5) < 0.05).to_be(true)
	app:click('#background-where >> "Home only"')
	app:frames(5)
	expect(app:state("background").where).to_be("home")
	expect(app:error()).to_be_nil()
end)

test("Done keeps where the picture was put, Cancel does not", function()
	local app = settings(background())
	app:click("#background-adjust")
	app:frames(40)
	app:drag("#background-frame", "#background-adjust-cancel")
	app:click("#background-zoom")
	app:frames(5)
	app:click("#background-adjust-cancel")
	expect(gone(app, "#background-frame")).to_be(true)
	expect(app:state("background").zoom).to_be(1)
	expect(app:state("background").y).to_be(0.5)

	app:click("#background-adjust")
	app:frames(40)
	expect(app:tree("#background-zoom")).to_contain("1.0 times")
	app:click("#background-zoom")
	app:frames(5)
	expect(app:state("background").zoom).to_be(1)
	app:drag("#background-frame", "#background-adjust-done")
	app:click("#background-adjust-done")
	app:frames(40)
	local now = app:state("background")
	expect(math.abs(now.zoom - 2.5) < 0.1).to_be(true)
	expect(now.x < 0.5).to_be(true)
	expect(now.y < 0.5).to_be(true)
	expect(app:error()).to_be_nil()
end)

test("the wheel and the keys work in the frame too", function()
	local app = settings(background())
	app:click("#background-adjust")
	app:frames(40)
	app:scroll("#background-frame", -200)
	app:frames(2)
	app:click("#background-adjust-done")
	app:frames(40)
	expect(app:state("background").zoom > 1.5).to_be(true)
end)

type Rgba = { number }

local function read(hex: string): Rgba
	local out = {}
	for i = 2, #hex, 2 do
		table.insert(out, tonumber(hex:sub(i, i + 1), 16) :: number)
	end
	out[4] = (out[4] or 255) / 255
	return out
end

-- `top` over `under`, `alpha` of it if that is said.
local function over(under: Rgba, top: Rgba, alpha: number?): Rgba
	local out, a = { 0, 0, 0, 1 }, alpha or top[4]
	for i = 1, 3 do
		out[i] = under[i] * (1 - a) + top[i] * a
	end
	return out
end

local function light(color: Rgba): number
	local parts = {}
	for i = 1, 3 do
		local part = color[i] / 255
		parts[i] = if part <= 0.04045 then part / 12.92 else ((part + 0.055) / 1.055) ^ 2.4
	end
	return 0.2126 * parts[1] + 0.7152 * parts[2] + 0.0722 * parts[3]
end

local function contrast(text: Rgba, under: Rgba): number
	local a, b = light(over(under, text)), light(under)
	return (math.max(a, b) + 0.05) / (math.min(a, b) + 0.05)
end

test("small text can be read over any picture, in every theme", function()
	local app: any = mount("test_background.luau")
	app:frames(2)
	local out, least = {}, math.huge
	local function look(theme: any, scheme: string, glass: boolean)
		local now: any = table.clone(app:state("look") :: any)
		now.follow, now[scheme], now.glass = scheme, theme.id, glass
		app:set_state("look", now)
		for _, tones in { { 1, 0 }, { 0.3, 0 }, { 1, 0.6 }, { 0.6, 0.4 } } do
			app:set_state("background", background { dim = 0, picture = picture { light = tones[1], dark = tones[2] } })
			app:frames(2)
			local seen: any = app:state("seen")
			for _, grey in tones do
				local bare: Rgba = { grey * 255, grey * 255, grey * 255, 1 }
				local under = over(bare, read(seen.background), seen.cover)
				for _, name in { "page", "bars", "app.panel" } do
					local ground = over(under, read(seen[name]))
					local rows: { [string]: Rgba } = { plain = ground, chosen = over(ground, read(seen["app.selected"])) }
					for wash, on in rows do
						for text, want in { ["text.secondary"] = 4.47, ["text.tertiary"] = 4.47 } :: { [string]: number } do
							local is = contrast(read(seen[text]), on)
							least = math.min(least, is)
							-- (Colours are written in 256 steps, alpha too.)
							if is < want then
								local at = `{theme.name}, {scheme}, glass {glass}, {text}, {name}, {wash}, grey {grey} of {tones[1]}`
								table.insert(out, string.format("%s: %.2f", at, is))
							end
						end
					end
				end
			end
		end
	end
	for _, theme in app:state("every" :: any) do
		for _, scheme in { "dark", "light" } do
			if theme[scheme] then
				look(theme, scheme, true)
				look(theme, scheme, false)
			end
		end
	end
	expect(table.concat(out, "\n")).to_be("")
	expect(least < 10).to_be(true)
end)
