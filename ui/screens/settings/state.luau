-- Which page of Settings shows, and the few things its pages share.

local B = require("../../bridge")
local look = require("../../ds/look")
local motion = require("../../ds/motion")
local nav = require("../nav")
local palettes = require("../../ds/palettes")
local panes = require("../panes")

local M = {}

M.page = ui.state("settings-page", "appearance")
-- What the field over the list looks for.
M.find = ui.state("settings-find", "")

function M.go(page: string)
	M.find:set("")
	M.page:set(page)
end

function M.show(page: string?)
	ui.batch(function()
		if page then
			M.go(page)
		end
		nav.lyrics:set(false)
		nav.library:set(false)
		nav.full:set(false)
		if panes.place:peek() == "over" then
			panes.close_aside()
		end
		nav.settings:set(true)
	end)
end

function M.close()
	nav.settings:set(false)
end

function M.toggle()
	if nav.settings:peek() then
		M.close()
	else
		M.show()
	end
end

-- Whatever else opens over the page takes their place.
ui.effect(function()
	if nav.library:get() or nav.lyrics:get() then
		nav.settings:set(false)
	end
end)

-- What Escape does here: first it clears the field, then it leaves.
function M.escape(): boolean
	if not nav.settings:peek() then
		return false
	elseif M.find:peek() ~= "" then
		M.find:set("")
	else
		M.close()
	end
	return true
end

-- Whether what is drawn was drawn for "reduce motion": how long a thing moves
-- is settled when it is made. The interface is made anew when that changes,
-- but not under the hand that changes it here.
M.still = ui.state("interface-still", motion.reduced_now())
ui.effect(function()
	local want = motion.reduced()
	if not nav.settings:get() then
		M.still:set(want)
	end
end)

-- The app reads the outputs, the storage and the themes folder only while
-- someone looks.
local told = false
ui.effect(function()
	local on = nav.settings:get()
	if on ~= told then
		told = on
		B.offer("settings_shown", { on = on })
		B.offer("themes_shown", { on = on })
	end
end)

-- Another page, the lyrics, or a pane that opens beside or over the page
-- takes Settings away: it would be hidden under them. The window's size and
-- the first song move the pane too, and mean nothing.
local place: string? = nil
ui.effect(function()
	local at = B.nav:get()
	local now = if at then at.uri else nil
	if place ~= nil and now ~= place then
		nav.settings:set(false)
	end
	place = now
end)
local before: { aside: string, width: number, song: boolean }? = nil
ui.effect(function()
	local now = { aside = `{panes.place:get()} {panes.aside:get()}`, width = ui.window.size:get().width, song = B.player:get() ~= nil }
	local was = before
	before = now
	local moved = was ~= nil and was.aside ~= now.aside and was.width == now.width and was.song == now.song
	if nav.settings:peek() and (nav.lyrics:get() or (moved and panes.place:peek() ~= "shut")) then
		nav.settings:set(false)
	end
end)

-- The settings themselves ----------------------------------------------------

function M.have(): boolean
	return B.settings:get() ~= nil
end

-- Only drawn where `have` is true.
function M.get(): B.Settings
	return B.settings:get() :: B.Settings
end

function M.set(name: string, value: any)
	B.send("set", { name = name, value = value })
end

-- Whether another player than Spotium's own makes the sound, which then
-- goes past what Spotium does to it.
function M.elsewhere(): boolean
	local app, player = B.spotify_app:get(), B.player:get()
	return (app ~= nil and app.status == "on") or (player ~= nil and (player :: any).device ~= nil)
end

-- Themes ---------------------------------------------------------------------

function M.themes(): { palettes.Theme }
	local out = table.clone(palettes.LIST)
	for _, theme in look.own() do
		table.insert(out, theme)
	end
	return out
end

-- Wears a theme: for light, for dark, or for each that it has.
function M.wear(theme: palettes.Theme, scheme: string?)
	local now = B.look:peek()
	local changes: { [string]: any } = {}
	if theme.light and scheme ~= "dark" then
		changes.light = theme.id
	end
	if theme.dark and scheme ~= "light" then
		changes.dark = theme.id
	end
	-- One that has nothing for how the window looks now would change nothing
	-- one sees.
	if scheme == nil and now.follow ~= "system" and changes[now.follow] == nil then
		changes.follow = if theme.dark then "dark" else "light"
	end
	look.set(changes)
end

return M
