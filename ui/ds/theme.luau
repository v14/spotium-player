-- The app's look: the theme the listener wears by day and by night, with
-- their accent, fonts and sizes. Set before anything is drawn, so that the
-- first frame already wears it, and again whenever a choice changes.

local B = require("../bridge")
local derive = require("./derive")
local lift = require("./lift")
local look = require("./look")
local motion = require("./motion")
local palettes = require("./palettes")
local type_sizes = require("./type")

ui.theme.tokens {
	app = {
		page = "{surface.base}",
		panel = "{surface.base}",
		glass = "{surface.overlay}",
		wash = "{surface.base}",
		bar = "{surface.overlay}",
		island = "{surface.overlay}",
		["island.edge"] = "{border}",
		["island.shadow"] = "{shadow.lg}",
		selected = "{pressed}",
		well = "{surface.raised}",
		field = "{surface.raised}",
		["field.hover"] = "{hover}",
		primary = "{text.primary}",
		["primary.hover"] = "{text.primary}",
		["primary.pressed"] = "{text.primary}",
		["primary.text"] = "{surface.overlay}",
		quiet = "{hover}",
		["quiet.hover"] = "{pressed}",
		["quiet.pressed"] = "{pressed}",
		heart = "{accent}",
		danger = "{accent}",
		groove = "{border.strong}",
		menu = "{popover.bg}",
		-- What floats in a window of its own (`pane.luau`).
		pane = "{popover.bg}",
		-- The filled part of a bar, and the tint of the two bars of glass
		-- where a theme has one (`look.bars`).
		fill = "{text.primary}",
		bars = "{surface.overlay}",
	},
	lyrics = {
		font = "{font.sans}",
		size = 32,
		line = 40,
		-- In a narrow window, and where the words have no times.
		small = 26,
		["small.line"] = 33,
		plain = 22,
		["plain.line"] = 32,
		-- A translation, under its line.
		under = 17.92,
		["under.line"] = 24.32,
		-- On the full screen player.
		full = 34,
		["full.line"] = 42,
		["full.under"] = 19.04,
		["full.under.line"] = 25.84,
		-- Beside the page.
		pane = 20,
		["pane.line"] = 26,
		["pane.plain"] = 16,
		["pane.plain.line"] = 24,
		["pane.under"] = 13,
		["pane.under.line"] = 18,
	},
}

ui.theme.load("ds/themes/dark.json")
ui.theme.load("ds/themes/light.json")

-- The words of the lyrics at the size they are drawn for, 32 points.
local LYRICS: { [string]: number } = {
	size = 32, line = 40, small = 26, ["small.line"] = 33, plain = 22, ["plain.line"] = 32, under = 17.92, ["under.line"] = 24.32,
	full = 34, ["full.line"] = 42, ["full.under"] = 19.04, ["full.under.line"] = 25.84,
	pane = 20, ["pane.line"] = 26, ["pane.plain"] = 16, ["pane.plain.line"] = 24, ["pane.under"] = 13, ["pane.under.line"] = 18,
}

local function fonts_and_sizes(now: B.Look, still: boolean, into: { [string]: any })
	if now.font ~= "" then
		into["font.sans"] = now.font
	end
	if now.lyrics_font ~= "" then
		into["lyrics.font"] = now.lyrics_font
	end
	type_sizes.tokens(now.text_size, into)
	local by = now.lyrics_size / 32
	if by ~= 1 then
		for name, points in LYRICS do
			-- None is too small to read.
			into[`lyrics.{name}`] = math.max(math.round(points * by), if name:find("line$") then 17 else 12)
		end
	end
	if still then
		for _, name in { "fast", "normal", "slow" } do
			into[`motion.duration.{name}`] = 0
		end
	end
end

local function tokens(scheme: derive.Scheme, now: B.Look, still: boolean): { [string]: any }
	local theme = look.worn(scheme)
	local options: derive.Options = { accent = look.accent(scheme), everywhere = now.accent_everywhere or theme.bold, solid = not now.glass }
	local out = if theme == palettes.DEFAULT
		then derive.over_default(scheme, options)
		else derive.look((theme :: any)[scheme], scheme, options).tokens
	-- (A theme has to say something.)
	out["app.fill"] = out["app.fill"] or "{text.primary}"
	lift.tokens(out, (theme :: any)[scheme])
	fonts_and_sizes(now, still, out)
	return out
end

-- What a scheme's theme was last made of, so that a choice that is not about
-- colours or text (a size, the tint) does not make it anew.
local worn: { [string]: string } = {}
local mode: string? = nil

local function same(tokens: { [string]: any }): string
	local out = {}
	for name, value in tokens do
		table.insert(out, `{name}={value}`)
	end
	table.sort(out)
	return table.concat(out, ";")
end

local function wear()
	local now, still = B.look:get(), motion.reduced()
	for _, scheme in { "dark", "light" } :: { derive.Scheme } do
		local made = tokens(scheme, now, still)
		local what = same(made)
		if worn[scheme] ~= what then
			worn[scheme] = what
			ui.theme.register { name = `worn-{scheme}`, type = scheme, extends = `spotium-{scheme}`, tokens = made }
		end
	end
	local draft = look.draft:get()
	local want = if draft then draft.scheme else now.follow
	if want ~= mode then
		mode = want
		if want == "dark" or want == "light" then
			ui.theme.set(`worn-{want}`)
		else
			ui.theme.follow_system { dark = "worn-dark", light = "worn-light" }
		end
	end
end

ui.effect(wear)

-- The size of everything is the window's zoom, which Cmd + and Cmd - change
-- too. Whichever moves, the other follows.
ui.effect(function()
	local size = B.look:get().size
	if math.abs(ui.window.zoom:peek() - size) > 0.001 then
		ui.window.zoom:set(size)
	end
end)
ui.effect(function()
	local zoom = ui.window.zoom:get()
	local size = math.clamp(zoom, look.SMALLEST, look.LARGEST)
	if size ~= zoom then
		ui.window.zoom:set(size)
	end
	if math.abs(B.look:peek().size - size) > 0.001 then
		look.set { size = size }
	end
end)

return {}
