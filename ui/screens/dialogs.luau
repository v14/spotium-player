-- What asks before it does: a new playlist's name, a playlist's details, a
-- folder's name, and whether to delete one of them.

local B = require("../bridge")
local Button = require("../ds/button")
local Field = require("../ds/field")
local Option = require("./option")
local blend = require("./blend")
local clear_queue = require("./clear_queue")
local comments = require("./comments")
local invite = require("./invite")
local jam = require("./jam")
local keeps = require("./keeps")
local local_dialogs = require("./local_dialogs")
local prompted = require("./prompted")
local rating = require("./rating")
local sheet = require("./sheet")

local M = {}

type Kind = "new" | "edit" | "delete" | "folder" | "rename" | "unfold"
type Ask = {
	kind: Kind,
	-- A playlist's uri, or a folder's id.
	uri: string?,
	name: string?,
	image: string?,
	-- Songs the new playlist starts with, or rows the new folder takes in.
	uris: { string }?,
}

local ask = ui.state("dialog", nil :: Ask?)

function M.create(uris: { string }?)
	ask:set { kind = "new", uris = uris }
end

function M.edit(uri: string, name: string, image: string?)
	ask:set { kind = "edit", uri = uri, name = name, image = image }
end

function M.delete(uri: string, name: string)
	ask:set { kind = "delete", uri = uri, name = name }
end

-- A new folder, with these rows of the sidebar in it.
function M.folder(ids: { string }?)
	ask:set { kind = "folder", uris = ids }
end

function M.rename_folder(id: string, name: string)
	ask:set { kind = "rename", uri = id, name = name }
end

function M.delete_folder(id: string, name: string)
	ask:set { kind = "unfold", uri = id, name = name }
end

function M.is_open(): boolean
	return ask:peek() ~= nil
end

local function close()
	ask:set(nil)
	keeps.forget_cover()
end

local trim, title = sheet.trim, sheet.title

local function buttons(yes: Node): Node
	return sheet.buttons(close, yes)
end

-- Whether a playlist is public.
local function may_see(public: State<boolean>): Node
	return Option {
		id = "playlist-public",
		label = "Public",
		text = "Anyone with the link can listen.",
		on = function()
			return public:get()
		end,
		act = function(on)
			public:set(on)
		end,
	}
end

local Create = ui.component(function(props: { ask: Ask }): Node
	local name = ui.use_state(props.ask.name or "")
	local uris = props.ask.uris
	local public = ui.use_state(false)
	local function save()
		local words = trim(name:peek())
		if words ~= "" then
			B.send("playlist_new", { name = words, uris = uris, public = if public:peek() then true else nil })
			close()
		end
	end
	return ui.column {
		w_full = true,
		gap = 16,
		title("New playlist"),
		Field { id = "playlist-name", label = "Name", placeholder = "My playlist", value = name, autofocus = true, on_submit = save },
		may_see(public),
		if uris
			then ui.text {
				if #uris == 1 then "The song is added to it." else `The {#uris} songs are added to it.`,
				text_size = "$type.12.5",
				color = "$text.secondary",
			}
			else nil,
		buttons(Button {
			id = "dialog-save",
			label = "Create",
			tone = "primary",
			disabled = function()
				return trim(name:get()) == ""
			end,
			on_click = save,
		}),
	}
end)

local Edit = ui.component(function(props: { ask: Ask }): Node
	local uri = props.ask.uri :: string
	-- The description and who may see it are known for the open page alone.
	local page = B.page:peek()
	local whole = page ~= nil and page.uri == uri
	local was = if whole then (page :: B.Page).description or "" else ""
	local name = ui.use_state(props.ask.name or "")
	local words = ui.use_state(was)
	local seen = if whole then (page :: B.Page).public else nil
	local public = ui.use_state(seen == true)
	local function save()
		local called = trim(name:peek())
		if called == "" then
			return
		end
		local change: any = { uri = uri }
		if called ~= props.ask.name then
			change.name = called
		end
		if whole and trim(words:peek()) ~= was then
			change.description = trim(words:peek())
		end
		if seen ~= nil and public:peek() ~= seen then
			change.public = public:peek()
		end
		if change.name or change.description or change.public ~= nil then
			B.send("playlist_edit", change)
		end
		keeps.save_cover(uri)
		close()
	end
	return ui.column {
		w_full = true,
		gap = 16,
		title("Edit details"),
		ui.row {
			w_full = true,
			gap = 16,
			items = "start",
			keeps.cover(uri, function()
				return props.ask.image
			end),
			ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 12,
				Field { id = "playlist-name", label = "Name", value = name, autofocus = true, on_submit = save },
				if whole
					then Field { id = "playlist-words", label = "Description", placeholder = "Say what it is about", value = words, lines = 2 }
					else nil,
			},
		},
		if seen ~= nil then may_see(public) else nil,
		buttons(Button {
			id = "dialog-save",
			label = "Save",
			tone = "primary",
			disabled = function()
				return trim(name:get()) == ""
			end,
			on_click = save,
		}),
	}
end)

-- A folder's name, new or changed.
local Folder = ui.component(function(props: { ask: Ask }): Node
	local id = props.ask.uri
	local name = ui.use_state(props.ask.name or "")
	local function save()
		local words = trim(name:peek())
		if words == "" then
			return
		end
		if id == nil then
			B.send("folder_new", { name = words, ids = props.ask.uris })
		elseif words ~= props.ask.name then
			B.send("folder_rename", { id = id, name = words })
		end
		close()
	end
	return ui.column {
		w_full = true,
		gap = 16,
		title(if id then "Rename folder" else "New folder"),
		Field { id = "folder-name", label = "Name", placeholder = "My folder", value = name, autofocus = true, on_submit = save },
		buttons(Button {
			id = "dialog-save",
			label = if id then "Save" else "Create",
			tone = "primary",
			disabled = function()
				return trim(name:get()) == ""
			end,
			on_click = save,
		}),
	}
end)

local function Delete(what: Ask): Node
	local folder = what.kind == "unfold"
	return ui.column {
		w_full = true,
		gap = 12,
		title(if folder then "Delete this folder?" else "Delete this playlist?"),
		sheet.words(
			if folder
				then `“{what.name}” goes, and the playlists in it stay in your library.`
				else `“{what.name}” leaves your library. People who saved it keep it.`
		),
		buttons(Button {
			id = "dialog-delete",
			label = "Delete",
			tone = "danger",
			on_click = function()
				if folder then
					B.send("folder_delete", { id = what.uri })
				else
					B.send("playlist_delete", { uri = what.uri })
				end
				close()
			end,
		}),
	}
end

local ABOUT: { [string]: { label: string, w: number, build: (now: Ask) -> Node } } = {
	new = { label = "New playlist", w = 400, build = function(now)
		return Create { ask = now }
	end },
	edit = { label = "Edit details", w = 520, build = function(now)
		return Edit { ask = now }
	end },
	delete = { label = "Delete this playlist?", w = 400, build = Delete },
	folder = { label = "New folder", w = 400, build = function(now)
		return Folder { ask = now }
	end },
	rename = { label = "Rename folder", w = 400, build = function(now)
		return Folder { ask = now }
	end },
	unfold = { label = "Delete this folder?", w = 400, build = Delete },
}

local function dialog(kind: Kind): Node
	local what = ABOUT[kind]
	return sheet.view {
		open = function()
			local now = ask:get()
			return now ~= nil and now.kind == kind
		end,
		on_close = close,
		label = what.label,
		w = what.w,
		build = function()
			return what.build(ask:peek() :: Ask)
		end,
	}
end

function M.view(): Node
	return ui.div {
		absolute = true,
		w = 0,
		h = 0,
		dialog("new"),
		dialog("edit"),
		dialog("delete"),
		dialog("folder"),
		dialog("rename"),
		dialog("unfold"),
		invite.view(),
		blend.view(),
		jam.view(),
		rating.view(),
		comments.view(),
		prompted.view(),
		clear_queue.view(),
		local_dialogs.view(),
	}
end

return M
