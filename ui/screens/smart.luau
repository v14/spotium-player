-- Smart Shuffle: Spotify plays a list out of order and puts songs of its own
-- between. Those carry a sparkle, and a press on it keeps the song.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local mine = require("./mine")
local now = require("./now")

local M = {}

-- The songs kept since, by the list that plays: their mark goes at the press.
local kept = ui.state("smart-kept", {} :: { [string]: boolean })

local function key(uri: string, context: string?): string
	return `{context or ""}\0{uri}`
end

-- Whether Smart Shuffle put a song among the others.
function M.is(uri: string): boolean
	local mixed: { string }? = B.mixed:get()
	return mixed ~= nil and table.find(mixed, uri) ~= nil and not kept:get()[key(uri, now.context:get())]
end

-- Whether it can be kept: the list that plays takes songs from the listener.
function M.can_keep(uri: string): boolean
	local context = now.context:peek()
	return context ~= nil and M.is(uri) and (context == B.LIKED or mine.has(context))
end

function M.keep(uri: string)
	local context = now.context:peek()
	if not context or not M.can_keep(uri) then
		return
	end
	kept:update(function(old)
		local out = table.clone(old)
		out[key(uri, context)] = true
		return out
	end)
	if context == B.LIKED then
		B.send("like", { uri = uri, on = true })
	else
		B.send("playlist_add", { uri = context, uris = { uri } })
	end
end

-- The sparkle beside a song that Smart Shuffle put in: `uri`, or the one that
-- plays.
function M.mark(uri: string?): Node
	local function read(): string?
		local p: B.Player? = B.player:get()
		return uri or (if p then p.uri else nil)
	end
	return ui.show(function()
		local song = read()
		return song ~= nil and M.is(song)
	end, function()
		return IconButton {
			icon = "sparkle",
			label = "Added by Smart Shuffle. Press to keep it.",
			size = 28,
			glyph = 14,
			color = "$accent",
			on_click = function()
				local song = read()
				if song then
					M.keep(song)
				end
			end,
		}
	end)
end

return M
