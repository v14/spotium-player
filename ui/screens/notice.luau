-- A short message from the app. It stays a few seconds, longer for an
-- error, and a click puts it away.

local B = require("../bridge")
local Icon = require("../ds/icon")
local motion = require("../ds/motion")

-- Kept outside, so that a notice put away on one screen stays away on the
-- next one.
local put_away = ui.state("notice-put-away", nil :: string?)

return ui.component(function(): Node
	local current = ui.computed(function(): string?
		local notice = B.notice:get()
		return if notice then notice.id else nil
	end)
	ui.effect(function()
		local id = current:get()
		if id == nil then
			return
		end
		local notice = B.notice:peek()
		ui.after(if notice and notice.tone == "error" then 7000 else 3200, function()
			if current:peek() == id then
				put_away:set(id)
			end
		end)
	end)
	return ui.presence(function()
		local id = current:get()
		return if id ~= put_away:get() then id else nil
	end, function(id)
		local notice = B.notice:peek() :: B.Notice
		local bad = notice.tone == "error"
		return ui.row {
			w_full = true,
			justify = "center",
			ui.row {
				id = "notice",
				role = if bad then "alert" else "status",
				gap = 9,
				px = 15,
				min_h = 36,
				py = 8,
				max_w = 480,
				items = "center",
				rounded = 18,
				bg = "$app.menu",
				border = 1,
				border_color = "$app.island.edge",
				shadow = "$shadow.md",
				on_click = function()
					put_away:set(id)
				end,
				if bad then Icon { "warning", size = 15, color = "$app.danger" } else nil,
				ui.text { notice.text, literal = true, text_size = "$type.13", lines = 3, truncate = true },
			},
		}
	end, { w_full = true, enter = motion.rise(8), exit = motion.fade(0) })
end)
