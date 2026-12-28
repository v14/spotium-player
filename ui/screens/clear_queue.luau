-- What asks before the queue is cleared: it can't be brought back.

local B = require("../bridge")
local Button = require("../ds/button")
local sheet = require("./sheet")

local M = {}

local open = ui.state("clear-queue", false)

local function close()
	open:set(false)
end

function M.ask()
	open:set(true)
end

function M.view(): Node
	return sheet.view {
		open = function()
			return open:get()
		end,
		on_close = close,
		label = "Clear queue",
		w = 340,
		build = function()
			return ui.column {
				w_full = true,
				gap = 12,
				sheet.title("Clear queue?"),
				sheet.words("You can't undo this."),
				sheet.buttons(close, Button {
					id = "clear-queue-yes",
					label = "Clear",
					tone = "primary",
					on_click = function()
						close()
						B.send("queue_clear")
					end,
				}),
			}
		end,
	}
end

return M
