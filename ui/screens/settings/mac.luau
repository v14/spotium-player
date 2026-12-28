-- The Mac: starting with it, its menu bar, notifications, links, and the
-- shortcuts that work in every app.

local B = require("../../bridge")
local IconButton = require("../../ds/icon_button")
local Switch = require("../../ds/switch")
local item = require("./item")
local state = require("./state")

local function switch(id: string, label: string, name: string): () -> Node
	return function()
		return Switch {
			id = id,
			label = label,
			on = function()
				return (state.get() :: any)[name]
			end,
			set = function(on)
				state.set(name, on)
			end,
		}
	end
end

-- Shortcuts ------------------------------------------------------------------

-- A key's place on the keyboard, and its name in the contract.
local NAMED: { [string]: string } = {
	Space = "space",
	[" "] = "space",
	ArrowLeft = "left",
	ArrowRight = "right",
	ArrowUp = "up",
	ArrowDown = "down",
	Enter = "return",
	Tab = "tab",
	Escape = "escape",
	Backspace = "delete",
	Minus = "-",
	Equal = "=",
	BracketLeft = "[",
	BracketRight = "]",
	Semicolon = ";",
	Quote = "'",
	Comma = ",",
	Period = ".",
	Slash = "/",
	Backslash = "\\",
	Backquote = "`",
}

-- `key` is what it types, for when the Mac does not say which key it was.
local function key_of(code: string?, key: string): string?
	code = code or (if key:match("^%a$") then `Key{key:upper()}` elseif key:match("^%d$") then `Digit{key}` else key)
	if code == nil then
		return nil
	end
	local letter = code:match("^Key(%u)$") or code:match("^Digit(%d)$")
	if letter then
		return letter:lower()
	end
	local f = tonumber(code:match("^F(%d+)$") or "")
	if f then
		return if f >= 1 and f <= 20 then `f{f}` else nil
	end
	return NAMED[code]
end

local SIGNS: { [string]: string } = {
	cmd = "⌘",
	alt = "⌥",
	ctrl = "⌃",
	shift = "⇧",
	left = "←",
	right = "→",
	up = "↑",
	down = "↓",
	["return"] = "↩",
	tab = "⇥",
	escape = "⎋",
	delete = "⌫",
	space = "Space",
}
local ORDER = { "ctrl", "alt", "shift", "cmd" }

-- "cmd+alt+right" as the Mac writes it: "⌥⌘→".
local function written(keys: string): string
	local held: { [string]: boolean } = {}
	local last = ""
	for _, part in keys:split("+") do
		if table.find(ORDER, part) then
			held[part] = true
		else
			last = part
		end
	end
	local out = ""
	for _, name in ORDER do
		if held[name] then
			out ..= SIGNS[name]
		end
	end
	return out .. (SIGNS[last] or last:upper())
end

local Recorder = ui.component(function(props: { id: string, label: string }): Node
	local listening: State<boolean> = ui.use_state(false)
	local hint = ui.use_state("")
	local function keys(): string?
		for _, shortcut in state.get().shortcuts do
			if shortcut.id == props.id then
				return shortcut.keys
			end
		end
		return nil
	end
	local function start()
		hint:set("Press the keys")
		listening:set(true)
	end
	return ui.row {
		gap = 4,
		shrink = 0,
		items = "center",
		ui.show(function()
			return keys() ~= nil and not listening:get()
		end, function()
			return IconButton {
				id = `shortcut-{props.id}-clear`,
				icon = "close",
				label = `Clear the shortcut for {props.label}`,
				size = 26,
				glyph = 13,
				on_click = function()
					B.send("shortcut", { id = props.id })
				end,
			}
		end),
		ui.row {
			id = `shortcut-{props.id}`,
			role = "button",
			label = function()
				local now = keys()
				return if listening:get()
					then `{props.label}: press the keys, or Escape to stop`
					else `{props.label}: {if now then written(now) else "not set"}`
			end,
			pressed = listening,
			focusable = true,
			capture_keys = listening :: any,
			w = 150,
			h = 32,
			px = 10,
			items = "center",
			justify = "center",
			rounded = 9,
			border = 1,
			border_color = function()
				return if listening:get() then "$accent" else "transparent"
			end,
			bg = "$app.field",
			hover = { bg = "$app.field.hover" },
			on_click = start,
			on_blur = function()
				listening:set(false)
			end,
			on_key = function(e)
				if not listening:peek() then
					if e.key == "Enter" or e.key == " " then
						start()
						return true
					elseif e.key == "Backspace" or e.key == "Delete" then
						if keys() then
							B.send("shortcut", { id = props.id })
						end
						return true
					end
					return nil
				end
				local any = e.cmd or e.alt or e.ctrl
				if e.key == "Escape" and not (any or e.shift) then
					listening:set(false)
					return true
				end
				local key = key_of(e.code, e.key)
				if key == nil then
					return true
				elseif not any and not key:match("^f%d+$") then
					hint:set("Add ⌘, ⌥ or ⌃")
					return true
				end
				local parts = {}
				for _, name in { "cmd", "alt", "ctrl", "shift" } do
					if (e :: any)[name] then
						table.insert(parts, name)
					end
				end
				table.insert(parts, key)
				listening:set(false)
				B.send("shortcut", { id = props.id, keys = table.concat(parts, "+") })
				return true
			end,
			ui.text {
				function()
					local now = keys()
					return if listening:get() then hint:get() elseif now then written(now) else "Not set"
				end,
				literal = true,
				truncate = true,
				text_size = "$type.13",
				weight = 500,
				color = function()
					return if keys() and not listening:get() then "$text.primary" else "$text.secondary"
				end,
			},
		},
	}
end)

local KEYS = {
	{ id = "toggle", title = "Play or pause" },
	{ id = "next", title = "Next song" },
	{ id = "previous", title = "Previous song" },
	{ id = "volume_up", title = "Volume up" },
	{ id = "volume_down", title = "Volume down" },
	{ id = "like", title = "Like the song" },
	{ id = "show", title = "Show Spotium" },
}

local shortcuts: { item.Row } = {}
for i, key in KEYS do
	local function now(): B.Shortcut?
		for _, shortcut in state.get().shortcuts do
			if shortcut.id == key.id then
				return shortcut
			end
		end
		return nil
	end
	shortcuts[i] = {
		title = key.title,
		words = "global shortcut keyboard keys hotkey",
		hidden = function()
			return now() == nil
		end,
		problem = function()
			local at = now()
			return if at then at.problem else nil
		end,
		control = function()
			return Recorder { id = key.id, label = key.title }
		end,
	}
end

return {
	id = "mac",
	title = "The Mac",
	icon = "computer",
	there = state.have,
	sections = {
		{
			title = "Around the Mac",
			rows = {
				{
					title = "Open when the Mac starts",
					words = "login start launch startup",
					control = switch("start-with-mac", "Open when the Mac starts", "start_with_mac"),
				},
				{
					title = "Show in the menu bar",
					text = "The song and its controls, beside the clock.",
					words = "tray icon status",
					control = switch("menu-bar", "Show in the menu bar", "menu_bar"),
				},
				{
					title = "Say when the song changes",
					text = "A notification, while Spotium is not in front.",
					words = "notification notify alert",
					control = switch("notify", "Say when the song changes", "notify"),
				},
				{
					title = "Open Spotify links",
					text = "Links to songs and playlists open in Spotium. The Mac asks you first.",
					words = "url default browser spotify:",
					control = switch("spotify-links", "Open Spotify links", "spotify_links"),
				},
			},
		},
		{
			title = "Shortcuts in every app",
			text = "They work while another app is in front.",
			rows = shortcuts,
		},
	},
} :: item.Page
