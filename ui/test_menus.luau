-- One menu with menus in menus, for the tests: nothing in the app goes this
-- deep, and the parts would allow it.

local Menu = require("./ds/menu")
local MenuItem = require("./ds/menu_item")

local picked = ui.state("picked", "")

local function line(label: string): Node
	return MenuItem {
		label = label,
		on_click = function()
			picked:set(label)
		end,
	}
end

return ui.div {
	id = "ground",
	w_full = true,
	h_full = true,
	context_menu_style = Menu.style,
	context_menu = function()
		return {
			Menu.pane {
				line("One"),
				Menu.more("Two", "folder", function()
					return {
						line("Two one"),
						Menu.more("Two two", "folder", function()
							return { line("Deep one"), line("Deep two") }
						end),
					}
				end),
				line("Three"),
			},
		}
	end,
}
