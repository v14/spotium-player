-- A button that is only an icon. It always has a name: what assistive
-- technology reads, and its tooltip.

local Icon = require("./icon")
local Tip = require("./tip")
local right_click = require("./right_click")

export type Props = {
	icon: string | () -> string,
	label: string | () -> string,
	on_click: () -> (),
	-- What a right click, or the Menu key, does.
	on_menu: (() -> ())?,
	size: number?,
	glyph: number?,
	color: any?,
	-- "ghost" (the default), "quiet" (a soft fill) or "primary".
	tone: ("ghost" | "quiet" | "primary")?,
	pressed: (() -> boolean)?,
	hidden: any?,
	invisible: any?,
	disabled: (() -> boolean)?,
	queries: any?,
	tooltip: boolean?,
	id: string?,
	shrink: number?,
	focusable: boolean?,
	on_focus: (() -> ())?,
	on_blur: (() -> ())?,
	children: Node?,
}

local FILL: { [string]: { rest: any, hover: any, active: any, ink: any } } = {
	ghost = { rest = nil, hover = "$hover", active = "$pressed", ink = "$text.secondary" },
	quiet = { rest = "$app.quiet", hover = "$app.quiet.hover", active = "$app.quiet.pressed", ink = "$text.primary" },
	primary = { rest = "$app.primary", hover = "$app.primary.hover", active = "$app.primary.pressed", ink = "$app.primary.text" },
}

return function(props: Props): Node
	local size = props.size or 28
	local off = props.disabled
	local tone = FILL[props.tone or "ghost"]
	local button: any = {
		id = props.id,
		role = "button",
		label = props.label,
		tooltip = if props.tooltip == false
			then nil
			elseif type(props.label) == "string" then props.label
			else Tip(props.label :: () -> string),
		tooltip_delay = 600,
		pressed = props.pressed,
		disabled = props.disabled,
		-- Said here too: zgx 0.4.1 leaves what is off from the start undimmed.
		opacity = if off then function()
			return if off() then 0.45 else 1
		end else nil,
		hidden = props.hidden,
		invisible = props.invisible,
		queries = props.queries,
		focusable = props.focusable ~= false,
		focus_on_press = false,
		w = size,
		h = size,
		shrink = 0,
		items = "center",
		justify = "center",
		rounded = if props.tone == "primary" or props.tone == "quiet" then size / 2 else 8,
		color = props.color or tone.ink,
		bg = tone.rest,
		hover = if props.tone == nil or props.tone == "ghost"
			then { bg = tone.hover, color = if props.color then nil else "$text.primary" }
			else { bg = tone.hover },
		active = { bg = tone.active, scale = 0.94 },
		on_click = props.on_click,
		on_focus = props.on_focus,
		on_blur = props.on_blur,
		context_menu = if props.on_menu
			then function()
				right_click.take()
				local menu = props.on_menu :: () -> ()
				menu()
				return nil
			end
			else nil,
		on_key = function(e: any): boolean?
			if (e.key == "Enter" or e.key == " ") and not (e.cmd or e.ctrl or e.alt) then
				props.on_click()
				return true
			end
			return nil
		end,
		props.children or Icon { props.icon :: any, size = props.glyph or 16 },
	}
	return ui.row(button)
end
