-- The plus over the library: a new playlist, and whatever else the account
-- can make or join.

local B = require("../bridge")
local IconButton = require("../ds/icon_button")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local account = require("./account")
local blend = require("./blend")
local dialogs = require("./dialogs")
local invite = require("./invite")
local jam = require("./jam")
local local_files = require("./local_files")
local nav = require("./nav")
local prompted = require("./prompted")

local M = {}

type Way = { label: string, icon: string, act: () -> (), shared: boolean? }

-- What there is beside a new playlist.
local function ways(): { Way }
	local out: { Way } = {}
	if account.can("folders") then
		table.insert(out, { label = "New folder", icon = "folder", act = function()
			dialogs.folder()
		end })
	end
	if prompted.can() then
		table.insert(out, { label = "Playlist from words", icon = "sparkle", act = prompted.make })
	end
	if local_files.can_import() then
		table.insert(out, { label = "Import to your library", icon = "upload", act = local_files.pick })
	end
	local own = #out + 1
	if blend.can() then
		table.insert(out, { label = "Blend with a friend", icon = "invite", act = blend.invite, shared = true })
	end
	if jam.can() and B.jam:get() == nil then
		table.insert(out, { label = "Start a Jam", icon = "jam", act = jam.start, shared = true })
	end
	if invite.can_join() then
		table.insert(out, { label = "Join with a link", icon = "link", act = invite.join, shared = true })
	end
	-- On its own it is no reason for a menu before the new playlist.
	if #out > 0 then
		table.insert(out, own, { label = "Local Files", icon = "folder-note", act = function()
			nav.open(B.LOCAL)
		end })
	end
	return out
end

-- `name`: its id, where there is a second one.
M.button = ui.component(function(props: { name: string? }): Node
	local open = ui.use_state(false)
	local function new()
		dialogs.create()
	end
	return Menu.menu {
		open = open,
		label = "Create",
		w = 214,
		anchor = IconButton {
			id = props.name or "new-playlist",
			icon = "plus",
			label = function()
				return if #ways() > 0 then "Create" else "New playlist"
			end,
			size = 32,
			glyph = 18,
			on_click = function()
				if #ways() > 0 then
					open:set(not open:peek())
				else
					new()
				end
			end,
		},
		lines = function()
			local out = { MenuItem { label = "New playlist", icon = "plus", on_click = new } }
			local shared = false
			for _, way in ways() do
				if way.shared and not shared then
					shared = true
					table.insert(out, Menu.line())
				end
				table.insert(out, MenuItem { label = way.label, icon = way.icon, on_click = way.act })
			end
			return out
		end,
	}
end)

return M
