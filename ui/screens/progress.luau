-- How far one is into an episode: a thin line, and nothing before it began
-- or once it was heard out.

local account = require("./account")

export type Of = { read uri: string?, progress_ms: number?, duration_ms: number?, finished: boolean? }

local M = {}

-- Heard out, or marked as that by the listener.
function M.done(it: Of): boolean
	if it.finished then
		return true
	end
	local uri = it.uri
	return uri ~= nil and uri:find("^spotify:episode:") ~= nil and account.on("finished", uri) == true
end

local function part(it: Of): number
	if M.done(it) or not it.progress_ms or not it.duration_ms or it.duration_ms <= 0 then
		return 0
	end
	return math.clamp(it.progress_ms / it.duration_ms, 0, 1)
end

function M.view(read: () -> Of, w: any?): Node
	return ui.show(function()
		return part(read()) > 0
	end, function()
		return ui.div {
			w = w or 72,
			h = 3,
			shrink = 0,
			rounded = 1.5,
			overflow = "hidden",
			bg = "$app.groove",
			aria_hidden = true,
			ui.div {
				h = 3,
				rounded = 1.5,
				bg = "$accent",
				w = function()
					return `{math.max(4, part(read()) * 100)}%`
				end,
			},
		}
	end)
end

return M
