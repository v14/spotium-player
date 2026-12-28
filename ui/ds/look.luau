-- What the listener chose of the look, for whoever draws. Each function is
-- tracked. Colours, fonts and sizes are tokens instead (`theme.luau`).

local B = require("../bridge")
local derive = require("./derive")
local palettes = require("./palettes")

local M = {}

M.SMALLEST, M.LARGEST = 0.8, 1.5

-- A theme being made in Settings, worn while it is.
export type Draft = { scheme: derive.Scheme, palette: palettes.Palette }
M.draft = ui.state("theme-draft", nil :: Draft?)

function M.set(changes: { [string]: any })
	B.offer("look", changes)
end

-- Every theme there is: the built-in ones, then the listener's own.
function M.own(): { palettes.Theme }
	local out: { palettes.Theme } = {}
	local themes = B.themes:get()
	local own: { B.OwnTheme } = if themes then themes.own else {}
	for i, one in own do
		out[i] = { id = one.id, name = one.name, dark = one.dark, light = one.light, from = one.from, own = true }
	end
	return out
end

function M.find(id: string): palettes.Theme?
	if id:sub(1, 4) ~= "own:" then
		return palettes.built_in(id)
	end
	for _, theme in M.own() do
		if theme.id == id then
			return theme
		end
	end
	return nil
end

-- The theme for a scheme. One that is gone, or has nothing for it, is
-- Spotium's own.
function M.worn(scheme: derive.Scheme): palettes.Theme
	local draft = M.draft:get()
	if draft and draft.scheme == scheme then
		return { id = "draft", name = "", [scheme] = draft.palette } :: any
	end
	local theme = M.find((B.look:get() :: any)[scheme])
	return if theme and (theme :: any)[scheme] then theme else palettes.DEFAULT
end

-- The accent in place of the theme's own, if the listener chose one.
-- A theme being made is shown with its own.
function M.accent(scheme: derive.Scheme): string?
	if M.draft:get() then
		return nil
	end
	local id = B.look:get().accent
	for _, accent in palettes.ACCENTS do
		if accent.id == id then
			return (accent :: any)[scheme]
		end
	end
	return nil
end

function M.scheme(): derive.Scheme
	local kind = ui.theme.kind()
	return if kind == "light" or kind == "high-contrast-light" then "light" else "dark"
end

-- The tint of the bars of glass along the window's top and foot: none for
-- Spotium's own theme, which leaves the glass as the Mac makes it.
-- (`any`, as a glass's tint takes nil but is not declared to.)
function M.bars(): any
	return if B.look:get().glass and M.worn(M.scheme()) == palettes.DEFAULT then nil else "$app.bars"
end

-- Whether to colour anything from an album cover.
function M.tint(): boolean
	return B.look:get().tint
end

-- Whether song rows are compact.
function M.compact(): boolean
	return B.look:get().compact
end

-- How large the lyrics are, against the 32 points they are drawn for. Text
-- has tokens for it; this is for what stands beside it.
function M.lyrics_scale(): number
	return B.look:get().lyrics_size / 32
end

-- How wide the lyrics may be, in points. nil for all there is.
function M.lyrics_width(): number?
	local width = B.look:get().lyrics_width
	return if width > 0 then width else nil
end

return M
