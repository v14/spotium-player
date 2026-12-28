-- From a theme's few colours to every token Spotium draws with: the glass,
-- the lines, what lights up under the pointer. What could not be read where
-- it is drawn is moved towards white or black until it can, and said so.

local ink = require("./ink")
local palettes = require("./palettes")

type Color = ink.Color
type Palette = palettes.Palette

export type Scheme = "dark" | "light"

export type Options = {
	-- In place of the theme's own accent.
	accent: string?,
	-- The play button, hearts, chips and bars wear the accent too.
	everywhere: boolean?,
	-- Nothing shows through anything.
	solid: boolean?,
}

-- A colour of the palette that had to change to be read.
export type Changed = { role: string, from: string, to: string }

export type Look = { tokens: { [string]: any }, changed: { Changed } }

local M = {}

-- How see-through each surface is, as Spotium's own theme has them.
local GLASS = {
	dark = { window = 0.8, wash = 0.55, panel = 0.6, glass = 0.6, bar = 0.78, island = 0.72 },
	light = { window = 0.8, wash = 0.8, panel = 0.55, glass = 0.6, bar = 0.82, island = 0.72 },
}

-- And how strongly the text's colour tints what lies on them.
local WASH = {
	dark = { hover = 0.05, pressed = 0.09, selected = 0.14, border = 0.07, subtle = 0.04, strong = 0.18, well = 0.07, field = 0.06, field_hover = 0.1, quiet = 0.08, quiet_hover = 0.12, quiet_pressed = 0.16, groove = 0.15, base = 0.03, raised = 0.06, thumb = 0.2, thumb_active = 0.36, edge = 0.1 },
	light = { hover = 0.04, pressed = 0.07, selected = 0.08, border = 0.14, subtle = 0.09, strong = 0.18, well = 0.06, field = 0.04, field_hover = 0.07, quiet = 0.05, quiet_hover = 0.08, quiet_pressed = 0.11, groove = 0.13, base = 0.02, raised = 0.04, thumb = 0.18, thumb_active = 0.34, edge = 0.1 },
}

-- What may lie behind the window's glass, once it is blurred.
local BEHIND: { [Scheme]: { Color } } = {
	dark = { ink.BLACK, { 128, 128, 128 } },
	light = { ink.WHITE, { 128, 128, 128 } },
}

-- How much of what floats is its own colour (`pane.luau`).
local PANE = 0.96

-- Text has to stand out this much, and marks and large text this much.
M.TEXT, M.MARK = 4.5, 3

type Full = {
	background: Color,
	raised: Color,
	text: Color,
	muted: Color,
	faint: Color,
	accent: Color,
	danger: Color,
	shell: Color,
	card: Color,
}

-- The palette as numbers, with what it leaves out worked out.
local function full(palette: Palette, scheme: Scheme, accent: string?): Full
	local dark = scheme == "dark"
	local background = ink.read(palette.background) or (if dark then ink.BLACK else ink.WHITE)
	local text = ink.read(palette.text) or (if dark then ink.WHITE else ink.BLACK)
	return {
		background = background,
		text = text,
		raised = ink.read(palette.raised) or ink.mix(background, text, if dark then 0.12 else 0.07),
		muted = ink.read(palette.muted) or ink.mix(background, text, 0.68),
		faint = ink.read(palette.faint) or ink.mix(background, text, 0.55),
		accent = ink.read(accent) or ink.read(palette.accent) or text,
		danger = ink.read(palette.danger) or (ink.read(if dark then "#f87171" else "#c62828") :: Color),
		shell = ink.read(palette.shell) or ink.mix(background, ink.BLACK, if dark then 0.35 else 0.06),
		card = ink.read(palette.card) or (if dark then ink.mix(background, text, 0.04) else ink.mix(background, ink.WHITE, 0.5)),
	}
end

-- Every colour of a palette, also those it leaves to be worked out.
function M.palette(palette: Palette, scheme: Scheme): { [string]: string }
	local out: { [string]: string } = {}
	for role, color in full(palette, scheme) :: { [string]: Color } do
		out[role] = ink.write(color)
	end
	return out
end

-- What words lie on, as they come out over whatever is behind the window.
local function surfaces(p: Full, scheme: Scheme): { Color }
	local glass = GLASS[scheme]
	local out = { p.background, p.card, ink.mix(p.background, p.card, glass.glass) }
	for _, behind in BEHIND[scheme] do
		table.insert(out, ink.mix(ink.mix(behind, p.shell, glass.window), p.card, glass.panel))
	end
	return out
end

local function washed(on: { Color }, color: Color, washes: { number }): { Color }
	local out = table.clone(on)
	for _, alpha in washes do
		for _, surface in on do
			table.insert(out, ink.mix(surface, color, alpha))
		end
	end
	return out
end

-- What is read on a fill of `color`: near black or white.
local function on_fill(color: Color): Color
	local black: Color = { 11, 11, 12 }
	return if ink.contrast(black, color) >= ink.contrast(ink.WHITE, color) then black else ink.WHITE
end

-- A filled button at rest, under the pointer and pressed.
local function fill(into: { [string]: any }, color: Color, scheme: Scheme)
	local text = on_fill(color)
	-- Away from its words, so that they never read worse.
	local away = if text == ink.WHITE then ink.BLACK else ink.WHITE
	into["app.primary"] = ink.write(color)
	into["app.primary.hover"] = ink.write(ink.mix(color, away, if scheme == "dark" then 0.18 else 0.12))
	into["app.primary.pressed"] = ink.write(ink.readable(ink.mix(color, if scheme == "dark" then ink.BLACK else away, if scheme == "dark" then 0.1 else 0.24), { text }, M.TEXT))
	into["app.primary.text"] = ink.write(text)
end

local function accents(into: { [string]: any }, accent: Color, p: Full, scheme: Scheme, everywhere: boolean?)
	into.accent = ink.write(accent)
	into["accent.hover"] = ink.write(ink.mix(accent, if scheme == "dark" then ink.WHITE else ink.BLACK, 0.18))
	into["accent.text"] = ink.write(on_fill(accent))
	into.selection = ink.write(ink.mix(p.background, accent, 0.5), 0.6)
	if everywhere then
		fill(into, accent, scheme)
		into["app.heart"] = ink.write(accent)
		into["app.fill"] = ink.write(accent)
	end
end

local function solid(into: { [string]: any }, p: Full, pop: Color)
	into.background = ink.write(p.shell)
	into["app.wash"] = ink.write(p.background)
	into["app.panel"] = ink.write(p.card)
	into["app.bar"] = ink.write(p.card)
	into["app.bars"] = ink.write(p.card)
	into["app.glass"] = ink.write(p.card)
	into["app.pane"] = ink.write(p.card)
	into["app.island"] = ink.write(pop)
	into["surface.overlay"] = ink.write(p.card)
	into["glass.tint"] = ink.write(p.card)
	into["glass.blur"] = 0
end

local function legible(p: Full, scheme: Scheme): { [string]: Color }
	local wash = WASH[scheme]
	local plain = surfaces(p, scheme)
	-- The washes are the text's own colour, so they move along with it.
	local text = p.text
	for _ = 1, 6 do
		local moved = ink.readable(text, washed(plain, text, { wash.selected, wash.quiet_pressed }), M.TEXT)
		if moved == text then
			break
		end
		text = moved
	end
	local lit = washed(plain, text, { wash.hover, wash.selected, wash.quiet_hover })
	return {
		text = text,
		muted = ink.readable(p.muted, lit, M.TEXT),
		faint = ink.readable(p.faint, washed(plain, text, { wash.hover }), M.TEXT),
		accent = ink.readable(p.accent, lit, M.TEXT),
		danger = ink.readable(p.danger, washed(plain, text, { wash.quiet_hover }), M.TEXT),
	}
end

-- What floats: the panel's colour. Behind it is the system's blur of whatever
-- is there, light or dark, which nobody can know. The colour moves away from
-- the words, and not the words, until they are read over all of it.
local function pane(card: Color, read: { [string]: Color }, scheme: Scheme): Color
	local wash = WASH[scheme]
	local away = if scheme == "dark" then ink.BLACK else ink.WHITE
	local lit = { wash.hover, wash.selected, wash.quiet_hover }
	local words: { [string]: { number } } = { text = lit, muted = lit, accent = lit, faint = { wash.hover }, danger = { wash.quiet_hover } }
	local out = card
	for step = 0, 10 do
		out = ink.mix(card, away, step * 0.05)
		local under = { ink.mix(ink.BLACK, out, PANE), ink.mix(ink.WHITE, out, PANE) }
		local least = math.huge
		for name, on in words do
			for _, surface in washed(under, read.text, on) do
				least = math.min(least, ink.contrast(read[name], surface))
			end
		end
		if least >= M.TEXT then
			break
		end
	end
	return out
end

-- Every token of a theme, and what of its palette was changed.
function M.look(palette: Palette, scheme: Scheme, options: Options?): Look
	local want: Options = options or {}
	local p = full(palette, scheme, want.accent)
	local glass, wash = GLASS[scheme], WASH[scheme]
	local dark = scheme == "dark"
	local read = legible(p, scheme)
	local text, card = read.text, p.card
	-- What floats over everything stands out from what it covers.
	local pop = if dark then ink.mix(card, p.raised, 0.5) else card

	local function tint(alpha: number): string
		return ink.write(text, alpha)
	end
	-- The palette's own raised colour where it can be told from the panel.
	local selected = tint(wash.selected)
	local chosen = ink.mix(card, p.raised, 0.85)
	if ink.contrast(chosen, card) >= 1.12 and ink.contrast(chosen, p.background) >= 1.12 then
		local least = math.huge
		for _, surface in surfaces(p, scheme) do
			local lit = ink.mix(surface, p.raised, 0.85)
			least = math.min(least, ink.contrast(text, lit), ink.contrast(read.muted, lit), ink.contrast(read.accent, lit))
		end
		if least >= M.TEXT then
			selected = ink.write(p.raised, 0.85)
		end
	end

	local tokens: { [string]: any } = {
		background = ink.write(p.shell, glass.window),
		["popover.bg"] = ink.write(pop),
		["surface.sunken"] = ink.write(p.shell, if dark then 0.76 else 0.5),
		["surface.base"] = tint(wash.base),
		["surface.raised"] = tint(wash.raised),
		["surface.overlay"] = ink.write(card, 0.88),
		["text.primary"] = ink.write(text),
		["text.secondary"] = ink.write(read.muted),
		["text.tertiary"] = ink.write(read.faint),
		["text.disabled"] = tint(0.28),
		border = tint(wash.border),
		["border.subtle"] = tint(wash.subtle),
		["border.strong"] = tint(wash.strong),
		hover = tint(wash.hover),
		pressed = tint(wash.pressed),
		danger = ink.write(read.danger),
		["scrollbar.thumb"] = tint(wash.thumb),
		["scrollbar.thumb.active"] = tint(wash.thumb_active),
		["glass.tint"] = ink.write(card, glass.glass),
		["app.page"] = ink.write(p.background),
		["app.wash"] = ink.write(p.background, glass.wash),
		["app.panel"] = ink.write(card, glass.panel),
		["app.glass"] = ink.write(card, glass.glass),
		["app.bar"] = ink.write(card, glass.bar),
		["app.bars"] = ink.write(card, glass.glass),
		["app.island"] = ink.write(pop, glass.island),
		["app.island.edge"] = tint(wash.edge),
		["app.menu"] = ink.write(card),
		["app.pane"] = ink.write(pane(card, read, scheme), PANE),
		["app.selected"] = selected,
		["app.well"] = tint(wash.well),
		["app.field"] = tint(wash.field),
		["app.field.hover"] = tint(wash.field_hover),
		["app.quiet"] = tint(wash.quiet),
		["app.quiet.hover"] = tint(wash.quiet_hover),
		["app.quiet.pressed"] = tint(wash.quiet_pressed),
		["app.groove"] = tint(wash.groove),
		["app.danger"] = ink.write(read.danger),
		["app.heart"] = ink.write(ink.readable(ink.read(if dark then "#ff7a93" else "#d6284c") :: Color, surfaces(p, scheme), M.MARK)),
		["app.fill"] = ink.write(text),
	}
	fill(tokens, text, scheme)
	accents(tokens, read.accent, p, scheme, want.everywhere)
	if want.solid then
		solid(tokens, p, pop)
	end

	local changed: { Changed } = {}
	for _, role in palettes.ROLES do
		local from, to = (p :: any)[role], read[role]
		-- An accent the listener chose is not the theme's to have changed.
		if to and to ~= from and (palette :: any)[role] and not (role == "accent" and want.accent) then
			table.insert(changed, { role = role, from = ink.write(from), to = ink.write(to) })
		end
	end
	return { tokens = tokens, changed = changed }
end

-- What the choices change of Spotium's own theme, which is drawn from its
-- files and not from a palette.
function M.over_default(scheme: Scheme, options: Options): { [string]: any }
	local own = palettes.DEFAULT :: any
	local p = full(own[scheme], scheme, options.accent)
	local tokens: { [string]: any } = {}
	if options.accent or options.everywhere then
		accents(tokens, legible(p, scheme).accent, p, scheme, options.everywhere)
	end
	if options.solid then
		solid(tokens, p, if scheme == "dark" then ink.read("#2a2a2f") :: Color else p.card)
	end
	return tokens
end

return M
