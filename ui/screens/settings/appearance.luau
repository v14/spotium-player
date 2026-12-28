-- Appearance: the theme by day and by night, the accent, what the window is
-- made of, how it moves, and its fonts and sizes.

local B = require("../../bridge")
local Choice = require("../../ds/choice")
local Icon = require("../../ds/icon")
local Preview = require("../../ds/preview")
local Select = require("../../ds/select")
local Stepper = require("../../ds/stepper")
local Switch = require("../../ds/switch")
local derive = require("../../ds/derive")
local item = require("./item")
local look = require("../../ds/look")
local motion = require("../../ds/motion")
local palettes = require("../../ds/palettes")
local state = require("./state")

local function chosen(): B.Look
	return B.look:get()
end

-- The mode -------------------------------------------------------------------

local MODES = {
	{ id = "system", label = "System", text = "As the Mac is" },
	{ id = "light", label = "Light", text = "Always light" },
	{ id = "dark", label = "Dark", text = "Always dark" },
}
local W, H = 152, 96

local function worn_key(mode: string): string
	local light, dark = look.worn("light"), look.worn("dark")
	local out = mode .. chosen().accent
	for _, palette in { if mode ~= "dark" then light.light else nil, if mode ~= "light" then dark.dark else nil } do
		out ..= palette.background .. palette.text .. palette.accent .. (palette.shell or "") .. (palette.card or "")
	end
	return out
end

local function card(mode: { id: string, label: string, text: string }): Node
	local function on(): boolean
		return chosen().follow == mode.id
	end
	local function pick()
		look.set { follow = mode.id }
	end
	return ui.column {
		id = `mode-{mode.id}`,
		role = "radio",
		label = `{mode.label}: {mode.text}`,
		checked = on,
		selected = on,
		focusable = true,
		focus_on_press = false,
		w = W + 8,
		gap = 8,
		items = "center",
		on_click = pick,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				pick()
				return true
			end
			return nil
		end,
		ui.div {
			p = 3,
			rounded = 12,
			border = 2,
			border_color = function()
				return if on() then "$accent" else "transparent"
			end,
			ui.presence(function()
				return worn_key(mode.id)
			end, function()
				return Preview {
					w = W,
					h = H,
					rounded = 8,
					light = if mode.id ~= "dark" then look.worn("light").light else nil,
					dark = if mode.id ~= "light" then look.worn("dark").dark else nil,
					accent = look.accent,
				}
			end, { w = W, h = H, enter = motion.fade_in(motion.FAST), exit = motion.fade(0, motion.FAST) }),
		},
		ui.text {
			mode.label,
			text_size = "$type.13",
			weight = 500,
			color = function()
				return if on() then "$text.primary" else "$text.secondary"
			end,
		},
	}
end

local function modes(): Node
	local row: any = { id = "modes", role = "radiogroup", focus_group = "horizontal", label = "Light or dark", w_full = true, gap = 12, flex_wrap = true }
	for i, mode in MODES do
		row[i] = card(mode)
	end
	return ui.row(row)
end

-- The themes -----------------------------------------------------------------

local function offered(scheme: () -> derive.Scheme): () -> { Select.Option }
	return function()
		local out: { Select.Option } = {}
		for _, theme in state.themes() do
			if (theme :: any)[scheme()] then
				table.insert(out, { id = theme.id, label = theme.name, group = if theme.own then "Yours" else "Built in" })
			end
		end
		table.insert(out, {
			id = "all",
			label = "All themes…",
			act = function()
				state.go("themes")
			end,
		})
		return out
	end
end

local function theme_select(label: string, id: string, scheme: () -> derive.Scheme): () -> Node
	return function()
		return Select {
			id = id,
			label = label,
			options = offered(scheme),
			value = function()
				return look.worn(scheme()).id
			end,
			pick = function(theme)
				look.set { [scheme()] = theme }
			end,
		}
	end
end

local function follows(): boolean
	return chosen().follow == "system"
end

-- The accent -----------------------------------------------------------------

local function dot(id: string, name: string, color: () -> string): Node
	local function on(): boolean
		return chosen().accent == id
	end
	return ui.row {
		id = `accent-{id}`,
		role = "radio",
		label = name,
		tooltip = name,
		checked = on,
		selected = on,
		focusable = true,
		focus_on_press = false,
		w = 32,
		h = 32,
		items = "center",
		justify = "center",
		rounded = 16,
		border = 2,
		border_color = function()
			return if on() then color() else "transparent"
		end,
		on_click = function()
			look.set { accent = id }
		end,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				look.set { accent = id }
				return true
			end
			return nil
		end,
		ui.row {
			w = 22,
			h = 22,
			rounded = 11,
			items = "center",
			justify = "center",
			bg = color :: any,
			-- The theme's own is told from a preset of the same colour.
			if id == "theme" then Icon { "swatch", size = 13, color = "$app.menu" } else nil,
		},
	}
end

local function accents(): Node
	local row: any = { id = "accents", role = "radiogroup", focus_group = "horizontal", label = "Accent colour", w_full = true, gap = 6, flex_wrap = true }
	row[1] = dot("theme", "The theme's own", function()
		local scheme = look.scheme()
		local palette = (look.worn(scheme) :: any)[scheme]
		return palette.accent
	end)
	for _, accent in palettes.ACCENTS do
		table.insert(
			row,
			dot(accent.id, accent.name, function()
				return (accent :: any)[look.scheme()]
			end)
		)
	end
	return ui.row(row)
end

-- Switches, fonts and sizes --------------------------------------------------

local function switch(id: string, label: string, name: string): () -> Node
	return function()
		return Switch {
			id = id,
			label = label,
			on = function()
				return (chosen() :: any)[name]
			end,
			set = function(on)
				look.set { [name] = on }
			end,
		}
	end
end

local function font_select(id: string, label: string, name: string, plain: string): () -> Node
	return function()
		local function font(): string
			return (chosen() :: any)[name]
		end
		local function gone(): boolean
			local fonts = B.fonts:get()
			return font() ~= "" and fonts ~= nil and table.find(fonts, font()) == nil
		end
		return Select {
			id = id,
			label = label,
			find = "Find a font",
			on_open = function()
				B.offer("fonts_wanted")
			end,
			options = function()
				local out: { Select.Option } = { { id = "", label = plain } }
				local fonts = B.fonts:get() or {}
				if font() ~= "" and table.find(fonts, font()) == nil then
					table.insert(out, { id = font(), label = if gone() then `{font()} (not installed)` else font() })
				end
				for _, family in fonts do
					table.insert(out, { id = family, label = family })
				end
				return out
			end,
			shown = function()
				return if font() == "" then plain elseif gone() then `{font()} (not installed)` else font()
			end,
			value = font,
			pick = function(family)
				look.set { [name] = family }
			end,
		}
	end
end

local function points(id: string, label: string, name: string, least: number, most: number, step: number): () -> Node
	return function()
		return Stepper {
			id = id,
			label = label,
			min = least,
			max = most,
			step = step,
			value = function()
				return (chosen() :: any)[name]
			end,
			set = function(value)
				look.set { [name] = value }
			end,
			text = function(value)
				return `{value} pt`
			end,
		}
	end
end

local SIZES: { Select.Option } = { { id = 0.8, label = "80%" }, { id = 0.9, label = "90%" }, { id = 1, label = "100%" }, { id = 1.1, label = "110%" }, { id = 1.25, label = "125%" }, { id = 1.5, label = "150%" } }
local WIDTHS: { Choice.Option } = { { id = 600, label = "Narrow" }, { id = 760, label = "Medium" }, { id = 960, label = "Wide" }, { id = 0, label = "Full" } }

-- The nearest of the steps, for a size that Cmd + brought between them.
local function step_of(size: number): number
	local best = 1
	for _, step in SIZES do
		local at = step.id :: number
		if math.abs(at - size) < math.abs(best - size) then
			best = at
		end
	end
	return best
end

-- Another area's: pictures behind the window (ui/screens/settings/background.luau).
local with_background, background = pcall(function(): any
	return (require :: any)("./background")
end)

local behind: item.Section = {
	title = "Background",
	words = "background picture image wallpaper blur dim cover effect",
	hidden = function()
		return not with_background
	end,
	node = function(): Node
		return if with_background then (background :: any).Section() else ui.div {}
	end,
}

return {
	id = "appearance",
	title = "Appearance",
	icon = "palette",
	sections = {
		{
			title = "Theme",
			id = "settings-theme",
			rows = {
				{ title = "Mode", words = "light dark system appearance night day", below = modes },
				{
					id = "row-theme-light",
					title = "Light theme",
					words = "colours colors day",
					hidden = function()
						return not follows()
					end,
					control = theme_select("Light theme", "theme-light", function()
						return "light" :: derive.Scheme
					end),
				},
				{
					title = "Dark theme",
					words = "colours colors night",
					hidden = function()
						return not follows()
					end,
					control = theme_select("Dark theme", "theme-dark", function()
						return "dark" :: derive.Scheme
					end),
				},
				{
					title = "Theme",
					words = "colours colors",
					hidden = follows,
					control = theme_select("Theme", "theme-one", function(): derive.Scheme
						return if chosen().follow == "light" then "light" else "dark"
					end),
				},
			},
		},
		behind,
		{
			title = "Colour",
			rows = {
				{
					title = "Accent colour",
					text = "For links, what is playing and what is chosen.",
					words = "color green spotify highlight",
					below = accents,
				},
				{
					title = "Accent colour throughout",
					text = "The play button, hearts, chips and bars wear it too.",
					words = "color everywhere",
					control = switch("accent-everywhere", "Accent colour throughout", "accent_everywhere"),
				},
				{
					title = "Colour from the cover",
					text = "Pages and lyrics take a hint of colour from the album cover.",
					words = "color tint album art gradient",
					control = switch("cover-tint", "Colour from the cover", "tint"),
				},
			},
		},
		{
			title = "Window",
			rows = {
				{
					title = "Interface size",
					text = "Everything larger or smaller. Cmd + and Cmd - do the same.",
					words = "zoom scale bigger",
					control = function()
						return Select {
							id = "interface-size",
							label = "Interface size",
							w = 110,
							options = function()
								return SIZES
							end,
							value = function()
								return step_of(chosen().size)
							end,
							shown = function()
								return `{math.round(chosen().size * 100)}%`
							end,
							pick = function(size)
								look.set { size = size }
							end,
						}
					end,
				},
				{
					title = "Compact song rows",
					text = "More songs in sight, without their covers.",
					words = "density small list",
					control = switch("compact-rows", "Compact song rows", "compact"),
				},
				{
					title = "Frosted glass",
					text = "What is behind the window shows through it. Off, everything is solid.",
					words = "transparency translucent liquid blur opaque",
					control = switch("frosted-glass", "Frosted glass", "glass"),
				},
				{
					title = "Reduce motion",
					words = "animation accessibility movement",
					text = function()
						return if ui.prefers.reduced_motion:get()
							then "On, as it is in the Mac's own settings."
							else "Things land at once, and fades stay short."
					end,
					control = function()
						return Switch {
							id = "reduce-motion",
							label = "Reduce motion",
							on = motion.reduced,
							disabled = function()
								return ui.prefers.reduced_motion:get()
							end,
							set = function(on)
								look.set { reduce_motion = on }
							end,
						}
					end,
				},
			},
		},
		{
			title = "Text",
			rows = {
				{ title = "Interface font", words = "typeface family", control = font_select("interface-font", "Interface font", "font", "Spotium's own") },
				{ title = "Interface text size", words = "font bigger smaller points", control = points("text-size", "Interface text size", "text_size", 11, 18, 1) },
			},
		},
		{
			title = "Lyrics",
			rows = {
				{ title = "Lyrics font", words = "typeface family", control = font_select("lyrics-font", "Lyrics font", "lyrics_font", "Interface font") },
				{ title = "Lyrics text size", words = "font bigger smaller points", control = points("lyrics-size", "Lyrics text size", "lyrics_size", 20, 48, 2) },
				{
					title = "Lyrics width",
					words = "column narrow wide",
					control = function()
						return Choice {
							id = "lyrics-width",
							label = "Lyrics width",
							options = WIDTHS,
							value = function()
								return chosen().lyrics_width
							end,
							pick = function(width)
								look.set { lyrics_width = width }
							end,
						}
					end,
				},
			},
		},
	},
} :: item.Page
