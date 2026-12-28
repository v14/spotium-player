-- How a line of a menu is drawn: an icon, words, and a check on the chosen
-- one. Screens use menu_item.luau, which also ties it to the lines around it.

local Icon = require("./icon")

export type Props = {
	label: string,
	icon: string?,
	on_click: () -> (),
	-- Given for a choice of several: whether it is the chosen one.
	checked: boolean?,
	-- What the chosen one has in place of a check: a picture, and its words.
	mark: { icon: string, says: string }?,
	-- Whether to tick it, and what that tick says to those who do not see it.
	ticked: (() -> boolean)?,
	tick: string?,
	-- It opens a menu of its own.
	more: boolean?,
	literal: boolean?,
	-- Whether keys used elsewhere, in a field over it, are at this line.
	lit: (() -> boolean)?,
	-- The pointer came onto it.
	on_over: (() -> ())?,
	on_mount: ((element: Element) -> ())?,
}

-- What the lines around one take from it.
export type Around = {
	-- The pointer came onto it, or left it.
	on_hover: (inside: boolean) -> (),
	-- Whether its own menu is open beside it.
	lit: (() -> boolean)?,
}

return function(props: Props, around: Around?): Node
	local ticked = props.ticked
	local lit = if around and around.lit then around.lit else props.lit
	return ui.menu_item {
		on_mount = props.on_mount,
		on_hover = function(inside: boolean)
			if around then
				around.on_hover(inside)
			end
			if inside and props.on_over then
				props.on_over()
			end
		end,
		label = props.label,
		description = if ticked
			then function()
				return if ticked() then props.tick or "" else ""
			end
			elseif props.mark then props.mark.says
			else nil,
		checked = props.checked,
		radio = if props.checked ~= nil then true else nil,
		on_click = props.on_click,
		w_full = true,
		h = 30,
		px = 9,
		gap = 10,
		items = "center",
		rounded = 6,
		color = "$text.primary",
		bg = if lit
			then function()
				return if lit() then "$hover" else "transparent"
			end
			else nil,
		hover = { bg = "$hover" },
		focus = { bg = "$hover" },
		if props.icon then Icon { props.icon, size = 15, color = "$text.secondary" } else nil,
		ui.text {
			props.label,
			literal = props.literal,
			grow = 1,
			basis = 0,
			min_w = 0,
			truncate = true,
			align = "left",
			text_size = "$type.13",
		},
		if props.checked then Icon { if props.mark then props.mark.icon else "check", size = 14, color = "$accent" } else nil,
		if ticked
			then ui.show(ticked, function()
				return Icon { "check-circle", size = 14, color = "$accent" }
			end)
			else nil,
		if props.more then Icon { "chevron", size = 14, color = "$text.tertiary" } else nil,
	}
end
