-- Words that lead somewhere: they underline under the pointer, and are plain
-- text while there is nowhere to go.

local Menu = require("./menu")

export type Props = {
	read: () -> string,
	-- What a press does, or nil for plain words.
	go: () -> (() -> ())?,
	id: string?,
	size: number?,
	weight: number?,
	color: any?,
	-- As wide as what holds it, or only as its words.
	fill: boolean?,
	-- What a right click on it opens.
	menu: (() -> { Node }?)?,
}

return function(props: Props): Node
	return ui.text {
		props.read,
		id = props.id,
		literal = true,
		role = "link",
		min_w = 0,
		max_w = "100%",
		shrink = 1,
		w_full = props.fill,
		truncate = true,
		align = "left",
		text_size = props.size or 13,
		weight = props.weight,
		color = props.color or "$text.secondary",
		disabled = function()
			return props.go() == nil
		end,
		dim = false,
		-- Plain words take no pointer: a disabled link would stop the wheel, and
		-- with it the page, under them.
		pointer_events = function()
			return if props.go() == nil then "none" else "auto"
		end,
		-- No words, no link.
		hidden = function()
			return props.read() == ""
		end,
		cursor = "pointer",
		hover = { underline = true },
		focus_on_press = false,
		context_menu_style = if props.menu then Menu.style else nil,
		context_menu = if props.menu
			then function(): { Node }?
				return (props.menu :: () -> { Node }?)()
			end
			else nil,
		on_click = function()
			local go = props.go()
			if go then
				go()
			end
		end,
	}
end
