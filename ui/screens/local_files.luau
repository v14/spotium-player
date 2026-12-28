-- Local Files: the songs in a folder on this Mac, and the files imported to
-- the account (docs/bridge/local.md). Here is what the page shows over its
-- songs, what the menus say, and how files come in. The dialogs are in
-- local_dialogs.luau.

local B = require("../bridge")
local Icon = require("../ds/icon")
local IconButton = require("../ds/icon_button")
local Note = require("../ds/note")
local Spinner = require("../ds/spinner")
local columns = require("./columns")
local motion = require("../ds/motion")
local press = require("./press")

local M = {}

-- What the window for picking files offers. The app looks into each one.
local KINDS = { "mp3", "m4a", "mp4", "flac", "wav", "aif", "aiff", "ogg", "oga", "opus", "aac" }
local MUSIC: { [string]: boolean } = {}
for _, kind in KINDS do
	MUSIC[kind] = true
end

type Add = (label: string, icon: string, act: () -> ()) -> ()

-- Whether an address is that of a file on this Mac.
function M.is_file(uri: string?): boolean
	return uri ~= nil and uri:find("^spotify:local:") ~= nil
end

-- Whether files can be imported: Spotify said how many hours there are.
function M.can_import(): boolean
	local files = B.local_files:get()
	return files ~= nil and files.hours ~= nil
end

function M.choose_folder()
	B.send("local_files", { on = true })
end

-- Picks files to import. Nothing is sent before the dialog is confirmed.
function M.pick()
	ui.task(function()
		local files = ui.open_files({ title = "Choose music to import", filters = { { "Music", KINDS } }, multiple = true }):await()
		local paths = {}
		for i, file in files or {} do
			paths[i] = file.path
		end
		if #paths > 0 then
			B.send("local_pick", { paths = paths })
		end
	end)
end

-- What is dropped on the window -------------------------------------------

local over = ui.state("local-over", false)

function M.hover(inside: boolean)
	over:set(inside and M.can_import())
end

function M.drop(files: any)
	over:set(false)
	if not M.can_import() then
		return
	end
	local paths = {}
	for _, file in files do
		local kind = file.name:lower():match("%.(%w+)$")
		if kind and MUSIC[kind] then
			table.insert(paths, file.path)
		end
	end
	if #paths > 0 then
		B.send("local_pick", { paths = paths })
	end
end

-- Says where files over the window would go.
function M.landing(): Node
	return ui.show(over, function()
		return ui.row {
			id = "local-landing",
			absolute = true,
			top = 0,
			left = 0,
			right = 0,
			bottom = 0,
			items = "center",
			justify = "center",
			pointer_events = "none",
			bg = "#00000073",
			ui.column {
				px = 36,
				py = 26,
				gap = 10,
				items = "center",
				rounded = 16,
				bg = "$app.menu",
				border = 1,
				border_color = "$border",
				shadow = "$shadow.lg",
				Icon { "upload", size = 30, color = "$accent" },
				ui.text { "Drop music to import it", text_size = "$type.16", weight = 650 },
				ui.text { "You choose what is sent before anything leaves this Mac.", text_size = "$type.13", color = "$text.secondary" },
			},
		}
	end)
end

-- Removing, and who may play ----------------------------------------------

export type Asked = { uris: { string }, name: string?, mac: boolean }
M.removing = ui.state("local-removing", nil :: Asked?)

-- Asks before it takes imported files out of the account. Whether there
-- were any among the rows.
function M.remove(rows: { B.Row }): boolean
	local uris: { string } = {}
	local name: string?, mac = nil, true
	for _, row in rows do
		if row.account and row.uri then
			table.insert(uris, row.uri)
			name = row.name
			mac = mac and row.mac == true
		end
	end
	if #uris == 0 then
		return false
	end
	M.removing:set { uris = uris, name = if #uris == 1 then name else nil, mac = mac }
	return true
end

-- What a song's menu says about an imported file.
function M.lines(add: Add, row: B.Row)
	local uri = row.uri
	if not row.account or not uri then
		return
	end
	-- Spotify shares a file once it is done with it.
	if row.playable ~= false then
		add("Share", "link", function()
			B.send("local_share", { uri = uri })
		end)
		add("People and access", "friends", function()
			B.send("local_people", { uri = uri })
		end)
	end
	add("Remove from your account", "trash", function()
		M.remove { row }
	end)
end

-- What the page's own menu says.
function M.page_lines(add: Add)
	if M.can_import() then
		add("Import to your library", "upload", M.pick)
	end
	local files = B.local_files:peek()
	add(if files and files.folder then "Choose another folder" else "Choose folder", "folder", M.choose_folder)
end

-- The page ----------------------------------------------------------------

-- The hours that were used, for the page's header.
function M.hours(): string?
	local files = B.local_files:get()
	local hours = if files then files.hours else nil
	return if hours then `{hours.used} of {hours.total} hr imported` else nil
end

function M.buttons(): Node
	return ui.row {
		gap = 6,
		shrink = 0,
		items = "center",
		ui.show(M.can_import, function()
			return IconButton {
				id = "local-import",
				icon = "upload",
				label = "Import to your library",
				size = 40,
				glyph = 22,
				on_click = M.pick,
			}
		end),
		IconButton {
			id = "local-folder",
			icon = "folder",
			label = "Choose the folder with your music",
			size = 40,
			glyph = 22,
			on_click = M.choose_folder,
		},
	}
end

local function said(id: string, icon: string, words: () -> string?): Node
	return ui.show(function()
		return words() ~= nil
	end, function()
		return ui.row {
			id = id,
			w_full = true,
			min_h = 30,
			pb = 8,
			gap = 9,
			items = "center",
			live = "polite",
			color = "$text.secondary",
			Icon { icon, size = 15 },
			ui.text {
				function()
					return words() or ""
				end,
				literal = true,
				grow = 1,
				basis = 0,
				min_w = 0,
				wrap = true,
				align = "left",
				text_size = "$type.13",
				line_height = "$line.18",
			},
		}
	end)
end

local STATUS: { [string]: string } = {
	waiting = "Waiting to be sent",
	processing = "Spotify is getting it ready. This can take a few minutes.",
}

-- A file on its way to the account.
local function importing(item: B.Importing, _index: any, live: State<any>): Node
	local id = item.id
	local function read(): B.Importing
		return live:get()
	end
	local function words(): string
		local now = read()
		if now.status == "sending" then
			return `Sending, {math.floor(now.share * 100)}%`
		elseif now.status == "failed" then
			return now.error or "It could not be imported."
		end
		return STATUS[now.status] or ""
	end
	local function failed(): boolean
		return read().status == "failed"
	end
	return ui.row {
		id = `importing-{id}`,
		role = "group",
		label = function()
			return `{read().title}, {words()}`
		end,
		w_full = true,
		min_h = 54,
		px = 14,
		py = 8,
		gap = 14,
		items = "center",
		rounded = 10,
		bg = "$app.quiet",
		ui.row {
			w = 24,
			shrink = 0,
			justify = "center",
			color = function()
				return if failed() then "$app.danger" else "$text.secondary"
			end,
			ui.show(failed, function()
				return Icon { "warning", size = 18 }
			end, function()
				return Spinner { size = 17 }
			end),
		},
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 3,
			ui.text {
				function()
					return read().title
				end,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.13.5",
				weight = 500,
			},
			ui.text {
				words,
				literal = true,
				w_full = true,
				wrap = true,
				align = "left",
				live = "polite",
				tabular = true,
				text_size = "$type.12",
				line_height = "$line.16",
				color = function()
					return if failed() then "$app.danger" else "$text.secondary"
				end,
			},
			ui.show(function()
				return read().status == "sending"
			end, function()
				return ui.progress {
					label = "Sent",
					value = ui.computed(function()
						return math.clamp(read().share, 0, 1)
					end),
					w_full = true,
					h = 3,
					mt = 3,
					rounded = 1.5,
					bg = "$app.groove",
					color = "$accent",
				}
			end),
		},
		ui.show(function()
			return failed() and read().again == true
		end, function()
			return IconButton {
				id = `importing-again-{id}`,
				icon = "refresh",
				label = `Try {item.title} again`,
				size = 32,
				on_click = function()
					B.send("local_again", { id = id })
				end,
			}
		end),
		-- What Spotify works on already can only be removed once it is done.
		ui.show(function()
			return read().status ~= "processing"
		end, function()
			return IconButton {
				id = `importing-stop-{id}`,
				icon = "close",
				label = function()
					return if failed() then `Take {read().title} off this list` else `Stop importing {read().title}`
				end,
				size = 32,
				glyph = 14,
				on_click = function()
					B.send(if live:peek().status == "failed" then "local_forget" else "local_stop", { id = id })
				end,
			}
		end),
	}
end

local ONLY = { { id = "all", label = "All" }, { id = "account", label = "Imported" }, { id = "mac", label = "On this Mac" } }

local function only(one: { id: string, label: string }): Node
	local function on(): boolean
		local files = B.local_files:get()
		return files ~= nil and files.only == one.id
	end
	local function choose()
		B.send("local_only", { only = one.id })
	end
	return ui.overlay {
		id = `local-only-{one.id}`,
		role = "button",
		label = one.label,
		pressed = on,
		focusable = true,
		focus_on_press = false,
		shrink = 0,
		h = 32,
		rounded = 16,
		bg = "$app.quiet",
		hover = { bg = "$app.quiet.hover" },
		active = { scale = 0.97 },
		on_click = choose,
		on_key = press(choose),
		ui.show(on, function()
			return ui.div {
				absolute = true,
				top = 0,
				left = 0,
				right = 0,
				bottom = 0,
				rounded = 16,
				bg = "$app.primary",
				layout_id = "local-only",
				layout_duration = motion.ms(260),
				layout_ease = motion.OUT,
			}
		end),
		ui.row {
			h = 32,
			px = 14,
			items = "center",
			color = function()
				return if on() then "$app.primary.text" else "$text.primary"
			end,
			ui.text { one.label, text_size = "$type.13", weight = 500 },
		},
	}
end

-- What stands between the page's buttons and its songs. `height` says how
-- high it is, for the page to know where its songs begin.
function M.over_songs(height: State<number>): Node
	local list = ui.computed(function(): { B.Importing }
		local files = B.local_files:get()
		return if files then files.importing else {}
	end)
	return ui.column {
		w_full = true,
		px = 16 + columns.INSET,
		on_resize = function(size: any)
			height:set(size.h)
		end,
		said("local-refused", "info", function()
			local files = B.local_files:get()
			return if files and files.refused then `{files.refused}.` else nil
		end),
		said("local-skipped", "warning", function()
			local files = B.local_files:get()
			local n = if files then files.skipped else 0
			return if n == 0
				then nil
				elseif n == 1 then "1 file in the folder can't be played here."
				else `{n} files in the folder can't be played here.`
		end),
		ui.show(function()
			return #list:get() > 0
		end, function()
			return ui.column {
				id = "importing",
				role = "list",
				label = "Being imported",
				w_full = true,
				pb = 12,
				ui.each(list, importing, {
					w_full = true,
					gap = 6,
					key = function(item: B.Importing)
						return item.id
					end,
				}),
			}
		end),
		ui.show(function()
			local files = B.local_files:get()
			return files ~= nil and ((files.files > 0 and files.imported > 0) or files.only ~= "all")
		end, function()
			return ui.row {
				id = "local-only",
				role = "group",
				label = "Which files show",
				w_full = true,
				pb = 14,
				gap = 8,
				only(ONLY[1]),
				only(ONLY[2]),
				only(ONLY[3]),
			}
		end),
	}
end

-- The page without a song.
function M.empty(): Node
	local function state(): string
		local files = B.local_files:get()
		if files == nil or (files.folder == nil and files.only ~= "account") then
			return "none"
		elseif files.reading then
			return "reading"
		end
		return if files.only == "account" then "account" else "folder"
	end
	return ui.presence(state, function(what)
		if what == "reading" then
			return Note { icon = "folder", title = "Reading your folder…" }
		elseif what == "account" then
			return Note { icon = "upload", title = "Nothing imported yet", text = "Files you import play on every device with your account." }
		end
		return Note {
			icon = "folder",
			title = if what == "none" then "Your own music goes here" else "No music in this folder",
			text = if what == "none"
				then "Choose the folder it is in. The songs stay on this Mac and play from there."
				else "MP3, FLAC and MP4 files play here. New ones show up by themselves.",
			button = {
				id = "local-choose",
				label = if what == "none" then "Choose folder…" else "Choose another folder…",
				on_click = M.choose_folder,
			},
		}
	end, { w_full = true, enter = motion.fade_in(motion.BASE) })
end

return M
