-- Invitations: one to edit a playlist of the listener's own, and the field
-- that takes any link somebody sent them.

local B = require("../bridge")
local Button = require("../ds/button")
local Field = require("../ds/field")
local account = require("./account")
local blend = require("./blend")
local jam = require("./jam")
local sheet = require("./sheet")

local M = {}

local open = ui.state("invite", nil :: ("edit" | "join")?)

local function close()
	open:set(nil)
end

-- The open playlist can be shared for others to edit.
function M.can(uri: string): boolean
	local sharing = B.sharing:get()
	return sharing ~= nil and sharing.uri == uri
end

function M.edit()
	open:set("edit")
end

function M.join()
	open:set("join")
end

-- Something can be joined with a link.
function M.can_join(): boolean
	return B.blend:get() ~= nil or account.can("jam")
end

local function Edit(): Node
	local function link(): string?
		local sharing = B.sharing:get()
		return if sharing then sharing.link else nil
	end
	local function pending(): boolean
		local sharing = B.sharing:get()
		return sharing ~= nil and sharing.pending
	end
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("Invite others to edit"),
		sheet.words(function()
			return if link()
				then "The link is copied. Whoever opens it in the next 7 days can add and remove songs."
				else "Whoever has the link can add and remove songs. It works for 7 days."
		end),
		ui.show(function()
			return link() ~= nil
		end, function()
			return sheet.link(function()
				return link() or ""
			end)
		end),
		sheet.buttons(
			close,
			ui.switch(function()
				return if pending() then "busy" elseif link() then "again" else "make"
			end, {
				busy = function()
					return sheet.busy("Making a link")
				end,
				again = function()
					return Button { id = "invite-again", label = "New link", on_click = function()
						B.send("playlist_invite")
					end }
				end,
				make = function()
					return Button { id = "invite-make", label = "Copy link", tone = "primary", on_click = function()
						B.send("playlist_invite")
					end }
				end,
			}),
			"Close"
		),
	}
end

type Link = "jam" | "playlist" | "blend" | "short" | "other" | "none"

-- What a link asks one to.
function M.reads(link: string): Link
	link = sheet.trim(link)
	if link == "" then
		return "none"
	elseif link:find("^https://spotify%.link/") or link:find("^https://spotify%.app%.link/") then
		return "short"
	elseif not link:find("^https://open%.spotify%.com/") then
		return "other"
	elseif link:find("/socialsession/", 1, true) then
		return "jam"
	elseif link:find("/playlist/", 1, true) and link:find("[?&]pt=") then
		return "playlist"
	elseif link:find("/blend", 1, true) then
		return "blend"
	end
	return "other"
end

local Join = ui.component(function(): Node
	local text = ui.use_state("")
	local what = ui.computed(function(): Link
		return M.reads(text:get())
	end)
	local function ready(): boolean
		local now = what:get()
		return now == "playlist" or (now == "jam" and account.can("jam")) or (now == "blend" and B.blend:get() ~= nil)
	end
	local function go()
		local now, link = what:peek(), sheet.trim(text:peek())
		if now == "playlist" then
			B.send("playlist_join", { link = link })
		elseif now == "jam" and account.can("jam") then
			jam.join(link)
		elseif now == "blend" and B.blend:peek() then
			blend.look(link)
		else
			return
		end
		close()
	end
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("Join with a link"),
		Field {
			id = "join-link",
			label = "Invitation",
			placeholder = "https://open.spotify.com/…",
			value = text,
			autofocus = true,
			on_submit = go,
		},
		ui.text {
			function()
				local now = what:get()
				if now == "jam" then
					return "You join this Jam as somebody in the same room. The music plays on the host's speaker."
				elseif now == "playlist" then
					return "You can add and remove songs in this playlist, and it goes into your library."
				elseif now == "blend" then
					return "You see whose Blend it is before you join."
				elseif now == "short" then
					return "Open this short link in a browser first, then paste the address it leads to."
				elseif now == "other" then
					return "This isn't an invitation to a Jam, a playlist or a Blend."
				end
				return "Paste an invitation to a Jam, a shared playlist or a Blend."
			end,
			id = "join-words",
			w_full = true,
			wrap = true,
			live = "polite",
			text_size = "$type.12.5",
			line_height = "$line.18",
			color = "$text.secondary",
		},
		sheet.buttons(close, Button {
			id = "join-go",
			label = "Join",
			tone = "primary",
			disabled = function()
				return not ready()
			end,
			on_click = go,
		}),
	}
end)

function M.view(): Node
	return ui.div {
		absolute = true,
		w = 0,
		h = 0,
		sheet.view {
			open = function()
				return open:get() == "edit" and B.sharing:get() ~= nil
			end,
			on_close = close,
			label = "Invite others to edit",
			w = 420,
			build = Edit,
		},
		sheet.view {
			open = function()
				return open:get() == "join"
			end,
			on_close = close,
			label = "Join with a link",
			w = 440,
			build = function()
				return Join {}
			end,
		},
	}
end

return M
