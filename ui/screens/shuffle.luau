-- Shuffle is one button wherever it is: off, on, Smart Shuffle where Spotify
-- offers it, and off again. A page's button is its own: the music follows it
-- when it plays from there, and starts that way otherwise.

local B = require("../bridge")
local dj = require("./dj")
local mode = require("./mode")

local M = {}

type Shuffled = { mode: B.Shuffling, smart: boolean }

local function words(now: Shuffled?): string
	if not now or now.mode == "off" then
		return "Turn on shuffle"
	elseif now.mode == "smart" then
		return "Turn off Smart Shuffle"
	end
	return if now.smart then "Turn on Smart Shuffle" else "Turn off shuffle"
end

local function button(id: string, read: () -> Shuffled?, act: () -> (), look: { size: number?, glyph: number?, disabled: () -> boolean }): Node
	return mode {
		id = id,
		icon = function()
			local now = read()
			return if now and now.mode == "smart" then "smart-shuffle" else "shuffle"
		end,
		label = function()
			return words(read())
		end,
		on = function()
			local now = read()
			return now ~= nil and now.mode ~= "off"
		end,
		act = act,
		size = look.size,
		glyph = look.glyph,
		disabled = look.disabled,
	}
end

-- One press on the player's.
function M.step()
	B.send("shuffle_step", {})
end

-- A player's.
function M.player(id: string): Node
	return button(id, function()
		local p: B.Player? = B.player:get()
		return if p then { mode = p.shuffling, smart = p.smart } else nil
	end, M.step, { disabled = dj.rests })
end

-- The open page's, or the open place's.
function M.page(id: string, which: "page" | "place", rests: () -> boolean): Node
	local function read(): B.PageShuffle?
		local all: B.Shuffles? = B.shuffling:get()
		return if not all then nil elseif which == "page" then all.page else all.place
	end
	return button(id, read, function()
		local now = read()
		if now then
			B.send("shuffle_step", { uri = now.uri })
		end
	end, {
		size = 40,
		glyph = 22,
		disabled = function()
			return rests() or read() == nil
		end,
	})
end

return M
