-- "Show all", or another word, at the end of a heading.

local press = require("./press")

return function(title: () -> string, act: () -> (), words: string?, id: string?): Node
	local word = words or "Show all"
	local link: any = {
		word,
		id = id,
		role = if words then "button" else "link",
		label = function()
			return `{word}: {title()}`
		end,
		focusable = true,
		focus_on_press = false,
		shrink = 0,
		cursor = "pointer",
		text_size = "$type.13",
		line_height = "$line.18",
		weight = 600,
		color = "$text.secondary",
		hover = { color = "$text.primary", underline = true },
		on_click = act,
		on_key = press(act),
	}
	return ui.text(link)
end
