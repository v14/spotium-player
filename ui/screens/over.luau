-- What opens over the whole window, the full screen player included: the
-- dialogs, the palette, the shortcuts, the playlist picker, the finder of
-- duplicates and an album that is not out yet.

local B = require("../bridge")
local Notice = require("./notice")
local check = require("./check")
local dialogs = require("./dialogs")
local full = require("./full")
local keeps = require("./keeps")
local palette = require("./palette")
local picker = require("./picker")
local shortcuts = require("./shortcuts")
local upcoming = require("./upcoming")

return function(): Node
	return ui.show(function()
		return B.session:get().status == "ready"
	end, function()
		return ui.overlay {
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			bottom = 0,
			pointer_events = "none",
			-- The window under the full screen player has its own, unseen.
			ui.show(full.covers, function()
				return ui.column { absolute = true, left = 12, right = 12, bottom = 132, pointer_events = "none", Notice {} }
			end),
			dialogs.view(),
			palette.view(),
			shortcuts.view(),
			picker.view(),
			keeps.question(),
			check.view(),
			upcoming.view(),
		}
	end)
end
