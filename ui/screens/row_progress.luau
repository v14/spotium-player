-- Under an episode's name in a list: how far one is into it.

local B = require("../bridge")
local progress = require("./progress")
local when = require("./when")

return function(row: State<any>): Node
	local function read(): B.Row
		return row:get()
	end
	return ui.show(function()
		local it = read()
		return (it.progress_ms or 0) > 0 or progress.done(it)
	end, function()
		return ui.row {
			gap = 10,
			items = "center",
			progress.view(read, 72),
			ui.text {
				function()
					local it = read()
					return when.left(it.duration_ms, it.progress_ms, progress.done(it)) or ""
				end,
				literal = true,
				text_size = "$type.12.5",
				line_height = "$line.17",
				color = "$text.secondary",
			},
		}
	end)
end
