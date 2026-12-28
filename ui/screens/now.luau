-- What is playing, as the rest of the screen asks about it.

local B = require("../bridge")

local M = {}

M.playing = ui.computed(function(): boolean
	local p = B.player:get()
	return p ~= nil and p.playing
end)

M.context = ui.computed(function(): string?
	local p = B.player:get()
	return if p then p.context else nil
end)

function M.idle(): boolean
	return B.player:get() == nil
end

M.episode = ui.computed(function(): boolean
	local p = B.player:get()
	return p ~= nil and p.episode == true
end)

-- Whether the app has the sound's side of the bridge: its settings are
-- there from the start.
M.sound = ui.computed(function(): boolean
	return B.settings:get() ~= nil
end)

-- Something else makes the sound: another device, or the Spotify app. What
-- shapes the sound here does nothing meanwhile.
M.away = ui.computed(function(): boolean
	local app, p = B.spotify_app:get(), B.player:get()
	return (app ~= nil and app.status == "on") or (p ~= nil and p.device ~= nil)
end)

-- The open page is the one that plays.
M.here = ui.computed(function(): boolean
	local page = B.page:get()
	return page ~= nil and M.context:get() == page.uri
end)

-- The row that plays, by its id, or by its song when the app gives none.
local row = ui.computed(function(): string?
	local p = B.player:get()
	return if p then p.row else nil
end)
local song = ui.computed(function(): string?
	local p = B.player:get()
	return if p and p.row == nil and M.here:get() then p.uri else nil
end)

function M.is_row(item: B.Row): boolean
	local id = row:get()
	if id ~= nil then
		return id == item.id
	end
	local uri = song:get()
	return uri ~= nil and uri == item.uri
end

-- A card's own thing plays: what the songs come from, or the song itself.
function M.is(uri: string): boolean
	local p = B.player:get()
	return p ~= nil and (p.context == uri or p.uri == uri)
end

-- Play what a card stands for, or pause it if it is what plays.
function M.toggle(uri: string, kind: string?)
	local p = B.player:peek()
	if p and (p.context == uri or p.uri == uri) then
		B.send("toggle")
	elseif kind == "song" then
		B.send("play_song", { uri = uri })
	else
		B.send("play_uri", { uri = uri })
	end
end

-- Play the open page, or pause it if it is what plays.
function M.toggle_page()
	if M.here:peek() then
		B.send("toggle")
	else
		B.send("play_page", {})
	end
end

return M
