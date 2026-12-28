-- A line of a menu.

local around = require("./menu_around")
local line = require("./menu_line")

return ui.component(function(props: line.Props): Node
	return line(props, around.line())
end) :: (props: line.Props) -> Node
