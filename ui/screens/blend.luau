-- Blend: a playlist of what two or more people like. One invites somebody to
-- one, or looks at an invitation and joins.

local B = require("../bridge")
local Button = require("../ds/button")
local Faces = require("./faces")
local Skeleton = require("../ds/skeleton")
local sheet = require("./sheet")

local M = {}

local open = ui.state("blend-open", nil :: ("invite" | "look")?)

local function read(): B.Blend?
	return B.blend:get()
end

function M.can(): boolean
	return read() ~= nil
end

function M.invite()
	open:set("invite")
end

-- Looks at an invitation. It joins nothing yet.
function M.look(link: string)
	open:set("look")
	B.send("blend_look", { link = link })
end

local function close()
	if open:peek() == "look" then
		B.send("blend_look", { link = "" })
	end
	open:set(nil)
end

local function pending(): boolean
	local blend = read()
	return blend ~= nil and blend.pending
end

local function Invite(): Node
	local function link(): string?
		local blend = read()
		return if blend then blend.link else nil
	end
	local function make()
		B.send("blend_invite")
	end
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("Blend with a friend"),
		sheet.words(function()
			return if link()
				then "The link is copied. Send it to one person: it works once."
				else "A Blend is a playlist of what you both like, new every day. Send the link to one person."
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
					return Button { id = "blend-again", label = "Invite another", on_click = make }
				end,
				make = function()
					return Button { id = "blend-make", label = "Copy link", tone = "primary", on_click = make }
				end,
			}),
			"Close"
		),
	}
end

local function Look(): Node
	local invitation = ui.computed(function()
		local blend = read()
		return if blend then blend.invitation else nil
	end)
	-- An answer that never came has left nothing to wait for.
	local function lost(): boolean
		return invitation:get() == nil and not pending()
	end
	local waited = ui.use_state(false)
	ui.after(400, function()
		waited:set(true)
	end)
	return ui.column {
		w_full = true,
		gap = 14,
		ui.switch(function()
			return if invitation:get() then "there" elseif lost() and waited:get() then "lost" else "loading"
		end, {
			loading = function()
				return ui.column {
					w_full = true,
					gap = 14,
					role = "status",
					label = "Reading the invitation",
					opacity = Skeleton.breath(),
					Skeleton.bar { w = 210, h = 18 },
					Skeleton.bar { w = 300, h = 12 },
				}
			end,
			lost = function()
				return ui.column {
					w_full = true,
					gap = 14,
					sheet.title("This invitation could not be read"),
					sheet.words("It may have been used already. Ask for a new link."),
				}
			end,
			there = function()
				local now = invitation:peek() :: any
				return ui.column {
					w_full = true,
					gap = 14,
					if #now.people > 0 then Faces(now.people, 52) else nil,
					sheet.title(function()
						local live: any = invitation:get() or now
						return live.title
					end),
					if now.subtitle then sheet.words(now.subtitle) else nil,
				}
			end,
		}),
		sheet.buttons(
			close,
			ui.show(function()
				local now = invitation:get()
				return now ~= nil and (now.can_join or now.uri ~= nil)
			end, function()
				return ui.show(pending, function()
					return sheet.busy("Joining")
				end, function()
					local now = invitation:peek() :: any
					return Button {
						id = "blend-join",
						label = if now.can_join then now.button or "Join" else "Open the Blend",
						tone = "primary",
						on_click = function()
							if now.can_join then
								B.send("blend_join")
							else
								B.send("open", { uri = now.uri })
								close()
							end
						end,
					}
				end)
			end),
			"Close"
		),
	}
end

function M.view(): Node
	-- Joined, the Blend's own page opens: the invitation has done its work.
	ui.effect(function()
		local blend, page = read(), B.page:get()
		local invitation = if blend then blend.invitation else nil
		if open:peek() == "look" and invitation and invitation.uri and page and page.uri == invitation.uri and not invitation.can_join then
			close()
		end
	end)
	return ui.div {
		absolute = true,
		w = 0,
		h = 0,
		sheet.view {
			open = function()
				return open:get() == "invite" and read() ~= nil
			end,
			on_close = close,
			label = "Blend with a friend",
			w = 420,
			build = Invite,
		},
		sheet.view {
			open = function()
				return open:get() == "look" and read() ~= nil
			end,
			on_close = close,
			label = "An invitation to a Blend",
			w = 420,
			build = Look,
		},
	}
end

return M
