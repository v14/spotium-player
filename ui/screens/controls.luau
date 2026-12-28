-- The buttons every player has: play, next and previous, and at their sides
-- shuffle and repeat, or 15 seconds back and on for an episode.

local B = require("../bridge")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Spinner = require("../ds/spinner")
local clock = require("./clock")
local dj = require("./dj")
local mode = require("./mode")
local now = require("./now")
local shuffle = require("./shuffle")

local M = {}

local function read(): B.Player?
	return B.player:get()
end

M.mode = mode

local NEXT_REPEAT = { off = "all", all = "one", one = "off" }

local function again(id: string): Node
	return M.mode {
		id = id,
		disabled = dj.rests,
		icon = function()
			local p = read()
			return if p and p["repeat"] == "one" then "repeat-one" else "repeat"
		end,
		label = function()
			local p = read()
			local how = if p then p["repeat"] else "off"
			return if how == "off" then "Repeat all" elseif how == "all" then "Repeat one" else "Turn off repeat"
		end,
		on = function()
			local p = read()
			return p ~= nil and p["repeat"] ~= "off"
		end,
		act = function()
			local p = B.player:peek()
			if p then
				B.send("repeat", { mode = NEXT_REPEAT[p["repeat"]] or "all" })
			end
		end,
	}
end

local function skip(id: string, seconds: number): Node
	return IconButton {
		id = id,
		icon = if seconds < 0 then "back-15" else "forward-15",
		label = if seconds < 0 then "Back 15 seconds" else "Forward 15 seconds",
		size = 32,
		glyph = 20,
		disabled = now.idle,
		on_click = function()
			clock.skip(seconds)
		end,
	}
end

local function step(id: string, icon: string, label: string, action: string, big: boolean?): Node
	return IconButton {
		id = id,
		icon = icon,
		label = label,
		size = if big then 40 else 32,
		glyph = if big then 22 else 18,
		color = "$text.primary",
		disabled = now.idle,
		on_click = function()
			B.send(action)
		end,
	}
end

local function toggle(id: string, big: boolean?): Node
	local glyph = if big then 24 else 17
	return IconButton {
		id = id,
		icon = "play",
		label = function()
			local p = read()
			return if p and p.playing then "Pause" else "Play"
		end,
		tone = "primary",
		size = if big then 52 else 34,
		disabled = now.idle,
		on_click = function()
			B.send("toggle")
		end,
		children = ui.switch(function()
			local p = read()
			if p and p.waiting then
				return "wait"
			end
			return if p and p.playing then "pause" else "play"
		end, {
			wait = function()
				return Spinner { size = glyph - 1, label = "Loading" }
			end,
			pause = Icon { "pause", size = glyph },
			play = Icon { "play", size = glyph },
		}),
	}
end

export type Props = {
	-- Goes before every button's id, for a player other than the bar.
	prefix: string?,
	big: boolean?,
	-- Only play, next and previous, and the 15 seconds of an episode.
	few: boolean?,
	gap: number?,
	-- What stands at the row's ends.
	before: Node?,
	after: Node?,
}

function M.row(props: Props): Node
	local prefix, big = props.prefix or "", props.big
	local function side(song: Node?, seconds: number, id: string): Node
		return ui.show(now.episode, function()
			return skip(prefix .. id, seconds)
		end, song)
	end
	return ui.row {
		gap = props.gap or 6,
		items = "center",
		justify = "center",
		props.before,
		side(if props.few then nil else shuffle.player(prefix .. "shuffle"), -15, "back-15"),
		step(prefix .. "previous", "previous", "Previous", "previous", big),
		toggle(prefix .. "toggle", big),
		step(prefix .. "next", "next", "Next", "next", big),
		side(if props.few then nil else again(prefix .. "repeat"), 15, "forward-15"),
		props.after,
	}
end

return M
