-- Which part of the library shows: the kinds, or the one chosen with a
-- cross before it that takes it off, and after Playlists whose they are.

local Icon = require("../ds/icon")
local chip_row = require("./chip_row")
local library = require("./library")
local press = require("./press")

export type Props = {
	name: string,
	-- What the chips' own ids start with.
	prefix: string,
	kind: State<library.Kind>,
	choose: (kind: library.Kind) -> (),
	h: number,
	px: number,
	pb: number?,
	chip: number,
	gap: number,
}

local look = ui.variants {
	variants = {
		on = {
			[true] = { bg = "$app.primary", color = "$app.primary.text" },
			[false] = { bg = "$app.quiet", color = "$text.primary", hover = { bg = "$app.quiet.hover" } },
		},
	},
	defaults = { on = false },
}

local function keys(kind: library.Kind): { string }
	local out: { string } = {}
	if kind == "all" then
		for _, one in library.KINDS do
			if library.has(one.kind) then
				table.insert(out, one.kind)
			end
		end
		return out
	end
	out = { "clear", kind }
	if kind == "playlists" then
		for _, one in library.BY do
			if library.has_by(one.by) then
				table.insert(out, `by-{one.by}`)
			end
		end
	end
	return out
end

return ui.component(function(props: Props): Node
	local kind, size = props.kind, props.chip
	local shown = ui.computed(function(): { string }
		return keys(kind:get())
	end)

	local function chip(key: string): Node
		local clear = key == "clear"
		local by = key:match("^by%-(.+)$") :: library.By?
		local label = ""
		if by then
			for _, one in library.BY do
				label = if one.by == by then one.label else label
			end
		else
			label = library.about(key :: library.Kind).label
		end
		local function on(): boolean
			return if by then library.by:get() == by else not clear and kind:get() == key
		end
		local function act()
			if by then
				library.by:set(if library.by:peek() == by then "all" else by)
			else
				library.by:set("all")
				props.choose(if clear or kind:peek() == key then "all" else key :: library.Kind)
			end
		end
		return ui.row {
			id = `{props.prefix}{key}`,
			role = "button",
			label = if clear then "Show everything" else label,
			pressed = if clear then nil else on,
			focusable = true,
			focus_on_press = false,
			shrink = 0,
			w = if clear then size else nil,
			h = size,
			px = if clear then 0 else math.round(size * 0.4),
			items = "center",
			justify = "center",
			rounded = size / 2,
			variants = look { on = on },
			active = { scale = 0.97 },
			on_click = act,
			on_key = press(act),
			if clear
				then Icon { "close", size = 14 }
				else ui.text { label, text_size = if size > 30 then "$type.13" else "$type.12.5", weight = 500 },
		}
	end

	return chip_row {
		name = props.name,
		label = "Show",
		h = props.h,
		px = props.px,
		pb = props.pb,
		arrow = size - 2,
		wheel = true,
		from_start = kind,
		chips = ui.each(shown, chip, {
			direction = "row",
			gap = props.gap,
			items = "center",
			key = function(key: string)
				return key
			end,
		}),
	}
end)
