-- Spotium's window in small, in a theme's colours: what one chooses a theme
-- by.

local derive = require("./derive")
local palettes = require("./palettes")

export type Props = {
	-- One theme, or the light one on the left and the dark one on the right.
	light: palettes.Palette?,
	dark: palettes.Palette?,
	accent: ((scheme: derive.Scheme) -> string?)?,
	w: number,
	h: number,
	rounded: number?,
}

type Colors = { shell: string, card: string, page: string, text: string, muted: string, faint: string, accent: string, raised: string }

-- Worked out once a palette: Settings draws the same ones over and over.
local kept: { [string]: Colors } = {}
local count = 0

local function colors(palette: palettes.Palette, scheme: derive.Scheme, accent: string?): Colors
	local key = scheme .. (accent or "")
	for _, role in palettes.ROLES do
		key ..= ((palette :: any)[role] or "-")
	end
	local had = kept[key]
	if had then
		return had
	end
	if count > 400 then
		kept, count = {}, 0
	end
	local all, read = derive.palette(palette, scheme), derive.look(palette, scheme, { accent = accent }).tokens
	local out = {
		shell = all.shell,
		card = all.card,
		page = all.background,
		raised = all.raised,
		text = read["text.primary"],
		muted = read["text.secondary"],
		faint = read["text.tertiary"],
		accent = read.accent,
	}
	kept[key] = out
	count += 1
	return out
end

local function window(c: Colors, w: number, h: number): Node
	-- Everything in twentieths of its height.
	local u = h / 20
	local function line(width: number, color: string, thick: number?): Node
		return ui.div { w = width, h = (thick or 1) * u, rounded = u, bg = color, shrink = 0 }
	end
	local side, pad = w * 0.27, 1.1 * u
	local function song(width: number, playing: boolean?): Node
		return ui.row { gap = u, items = "center", ui.div { w = 1.8 * u, h = 1.8 * u, rounded = u * 0.4, bg = c.raised }, line(width * w, if playing then c.accent else c.muted, 0.9) }
	end
	return ui.column {
		w = w,
		h = h,
		p = pad,
		gap = 0.8 * u,
		bg = c.shell,
		ui.row {
			grow = 1,
			basis = 0,
			w_full = true,
			gap = 0.8 * u,
			ui.column {
				w = side,
				h_full = true,
				p = 1.2 * u,
				gap = 1.2 * u,
				rounded = 1.3 * u,
				bg = c.card,
				line(side * 0.6, c.text),
				line(side * 0.72, c.faint, 0.8),
				line(side * 0.5, c.faint, 0.8),
				line(side * 0.64, c.faint, 0.8),
			},
			ui.column {
				grow = 1,
				basis = 0,
				h_full = true,
				p = 1.4 * u,
				gap = 1.1 * u,
				rounded = 1.3 * u,
				bg = c.page,
				overflow = "hidden",
				ui.row {
					w_full = true,
					items = "center",
					justify = "between",
					line(w * 0.24, c.text, 1.6),
					ui.div { w = 2.8 * u, h = 2.8 * u, rounded = 1.4 * u, bg = c.accent },
				},
				song(0.3),
				song(0.22, true),
				song(0.27),
			},
		},
		ui.row {
			w_full = true,
			h = 2.8 * u,
			px = 1.2 * u,
			rounded = 1.2 * u,
			items = "center",
			justify = "between",
			bg = c.card,
			line(w * 0.14, c.muted, 0.8),
			line(w * 0.34, c.accent, 0.7),
			line(w * 0.1, c.faint, 0.8),
		},
	}
end

return function(props: Props): Node
	local w, h = props.w, props.h
	local accent = props.accent
	local function drawn(scheme: derive.Scheme, palette: palettes.Palette): Node
		return window(colors(palette, scheme, if accent then accent(scheme) else nil), w, h)
	end
	local inside: Node
	if props.light and props.dark then
		inside = ui.row {
			w = w,
			h = h,
			ui.div { w = w / 2, h = h, overflow = "hidden", ui.div { absolute = true, left = 0, top = 0, w = w, h = h, drawn("light", props.light) } },
			ui.div { w = w / 2, h = h, overflow = "hidden", ui.div { absolute = true, left = -w / 2, top = 0, w = w, h = h, drawn("dark", props.dark) } },
		}
	elseif props.light then
		inside = drawn("light", props.light)
	elseif props.dark then
		inside = drawn("dark", props.dark)
	else
		inside = ui.div { w = w, h = h }
	end
	return ui.div {
		aria_hidden = true,
		w = w,
		h = h,
		shrink = 0,
		rounded = props.rounded or 8,
		overflow = "hidden",
		border = 1,
		border_over = true,
		border_color = "$border",
		inside,
	}
end
