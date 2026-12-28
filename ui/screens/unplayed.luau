-- Of a podcast: only the episodes one has not heard out.

local B = require("../bridge")
local pill = require("./pill")

return function(read: () -> B.Page): Node
	return ui.show(function()
		return read().unplayed ~= nil
	end, function()
		return pill.view {
			id = "unplayed",
			label = "Unplayed",
			on = function()
				return read().unplayed == true
			end,
			press = function()
				B.send("unplayed", { on = read().unplayed ~= true })
			end,
			toggles = true,
		}
	end)
end
