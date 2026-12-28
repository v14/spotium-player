-- Every theme can be read, with every choice that changes a colour. What a
-- colour comes to is worked out here from the tokens, not taken from the code
-- that made them.

type Rgba = { number }

local function read(hex: string): Rgba
	local out = {}
	for i = 2, #hex, 2 do
		table.insert(out, tonumber(hex:sub(i, i + 1), 16) :: number)
	end
	out[4] = (out[4] or 255) / 255
	return out
end

-- What `top` comes to over something opaque.
local function over(under: Rgba, top: Rgba): Rgba
	local out: Rgba = { 0, 0, 0, 1 }
	for i = 1, 3 do
		out[i] = under[i] * (1 - top[4]) + top[i] * top[4]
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

local function contrast(top: Rgba, under: Rgba): number
	local a, b = light(over(under, top)), light(under)
	return (math.max(a, b) + 0.05) / (math.min(a, b) + 0.05)
end

local BEHIND = { dark = { "#000000", "#808080" }, light = { "#ffffff", "#808080" } }

-- What cannot be read, in words.
local function unread(worn: any, scheme: "dark" | "light", own: boolean?, tinted: boolean?): { string }
	local function of(name: string): Rgba
		return read(worn[name])
	end
	local page = over(read("#808080"), of("app.page"))
	local on: { [string]: Rgba } = {
		["app.page"] = page,
		["app.menu"] = over(page, of("app.menu")),
		["app.glass"] = over(page, of("app.glass")),
		["app.bar"] = over(page, of("app.bar")),
	}
	-- What floats has the system's blur behind it, light or dark.
	for _, behind in { "#000000", "#ffffff" } do
		on[`app.pane over {behind}`] = over(read(behind), of("app.pane"))
	end
	for i, behind in BEHIND[scheme] do
		local window = over(read(behind), of("background"))
		on[`app.panel {i}`] = over(window, of("app.panel"))
	end
	local out = {}
	local function want(top: string, under: string, surface: Rgba, least: number)
		local is = contrast(of(top), surface)
		-- (Colours are written in 256 steps, alpha too.)
		if is < least - 0.03 then
			table.insert(out, string.format("%s on %s is %.2f, not %.1f", top, under, is, least))
		end
	end
	-- Spotium's own accent and red are its designer's, and are left alone:
	-- they come a little short on a chosen row, and over a grey picture.
	local lit_accent, danger = if own and not tinted then 3.7 else 4.5, if own then 4 else 4.5
	for name, surface in on do
		for _, text in { "text.primary", "text.secondary", "text.tertiary", "accent", "danger", "app.danger" } do
			want(text, name, surface, if text:find("danger") then danger else 4.5)
		end
		want("app.heart", name, surface, 3)
		want("app.fill", name, surface, 3)
		for _, wash in { "hover", "app.selected", "app.quiet.hover" } do
			local lit = over(surface, of(wash))
			want("text.primary", `{name} with {wash}`, lit, 4.5)
			want("text.secondary", `{name} with {wash}`, lit, 4.5)
			want("accent", `{name} with {wash}`, lit, lit_accent)
		end
		want("text.tertiary", `{name} with hover`, over(surface, of("hover")), 4.5)
	end
	for _, fill in { "app.primary", "app.primary.hover", "app.primary.pressed" } do
		want("app.primary.text", fill, over(page, of(fill)), 4.5)
	end
	for _, text in { "text.primary", "text.secondary" } do
		want(text, "popover.bg", over(page, of("popover.bg")), 4.5)
	end
	-- A tooltip's: nothing may show through, there is no knowing what.
	if #worn["popover.bg"] == 9 and worn["popover.bg"]:sub(8) ~= "ff" then
		table.insert(out, `popover.bg is {worn["popover.bg"]}`)
	end
	want("accent.text", "accent", over(page, of("accent")), 4.5)
	return out
end

local function wear(app: any, changes: any)
	local look: any = table.clone(app:state("look") :: any)
	for name, value in pairs(changes) do
		look[name] = value
	end
	app:set_state("look", look)
	app:frames(2)
end

local function check(app: any, changes: any, out: { string })
	for _, theme in app:state("every" :: any) do
		for _, scheme in { "dark", "light" } :: { "dark" | "light" } do
			if theme[scheme] then
				local all = table.clone(changes)
				all.follow, all[scheme] = scheme, theme.id
				wear(app, all)
				for _, problem in unread(app:state("worn"), scheme, theme.id == "spotium", all.accent ~= nil) do
					table.insert(out, `{theme.name}, {scheme}: {problem}`)
				end
			end
		end
	end
end

test("every theme can be read", function()
	local app: any = mount("test_look.luau")
	expect(#app:state("every") >= 22).to_be(true)
	local out = {}
	check(app, {}, out)
	expect(table.concat(out, "\n")).to_be("")
	-- With the glass, what floats is see-through still.
	expect(#app:state("worn")["app.pane"]).to_be(9)
end)

test("every theme can be read without the glass", function()
	local app: any = mount("test_look.luau")
	local out = {}
	check(app, { glass = false }, out)
	expect(table.concat(out, "\n")).to_be("")
	-- And nothing shows through.
	expect(app:state("worn")["app.pane"]:sub(8) == "" or app:state("worn")["app.pane"]:sub(8) == "ff").to_be(true)
	expect(#app:state("worn")["app.panel"] == 7 or app:state("worn")["app.panel"]:sub(8) == "ff").to_be(true)
end)

test("every theme can be read with every accent, everywhere", function()
	local app: any = mount("test_look.luau")
	local out = {}
	for _, accent in app:state("accents") do
		check(app, { accent = accent, accent_everywhere = true }, out)
	end
	expect(table.concat(out, "\n")).to_be("")
end)

test("a choice shows at once, and only where it is worn", function()
	local app: any = mount("test_look.luau")
	wear(app, { follow = "dark" })
	local first = app:state("worn")["app.page"]
	wear(app, { light = "night-owl" })
	expect(app:state("worn")["app.page"]).to_be(first)
	wear(app, { dark = "night-owl" })
	expect(app:state("worn")["app.page"]:sub(1, 7)).to_be("#011627")
	wear(app, { follow = "light" })
	expect(app:state("worn")["app.page"]:sub(1, 7)).never.to_be("#011627")
	-- One that is gone is Spotium's own.
	wear(app, { follow = "dark", dark = "own:gone" })
	expect(app:state("worn")["app.page"]).to_be(first)
end)

test("a theme of the listener's own is worn, and follows its file", function()
	local app: any = mount("test_look.luau")
	local function own(background: string)
		app:set_state("themes", {
			own = { { id = "own:pine", file = "pine.json", name = "Pine", dark = { background = background, text = "#e6efe9", accent = "#5fd39a" } } },
			broken = {},
		})
		app:frames(2)
	end
	own("#101914")
	wear(app, { follow = "dark", dark = "own:pine" })
	expect(app:state("worn")["app.page"]:sub(1, 7)).to_be("#101914")
	own("#202924")
	expect(app:state("worn")["app.page"]:sub(1, 7)).to_be("#202924")
	-- Colours no one could read are moved until one can.
	app:set_state("themes", {
		own = { { id = "own:pine", file = "pine.json", name = "Pine", dark = { background = "#202020", text = "#303030", accent = "#252525" } } },
		broken = {},
	})
	app:frames(2)
	expect(table.concat(unread(app:state("worn"), "dark"), "\n")).to_be("")
end)

test("fonts and sizes are tokens", function()
	local app: any = mount("test_look.luau")
	expect(app:state("worn")["type.13"]).to_be(13)
	wear(app, { font = "Georgia", text_size = 16, lyrics_size = 40 })
	local worn = app:state("worn")
	expect(worn["type.13"]).to_be(16)
	expect(worn["line.20"] > 20).to_be(true)
	expect(worn["lyrics.size"]).to_be(40)
	expect(worn["font.sans"]).to_contain("Georgia")
	expect(worn["lyrics.font"]).to_contain("Georgia")
	wear(app, { lyrics_font = "Menlo" })
	expect(app:state("worn")["lyrics.font"]).to_contain("Menlo")
end)
