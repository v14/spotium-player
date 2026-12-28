-- What a listener keeps, as docs/bridge/keeps.md has it: songs that play
-- next, a song hidden in Spotify's playlists, a playlist's own cover, the
-- queue as a playlist, and the question before a song is added twice. Each
-- is a small piece that the menus and dialogs put in their place.

local B = require("../bridge")
local Button = require("../ds/button")
local Cover = require("../ds/cover")
local Icon = require("../ds/icon")
local Spinner = require("../ds/spinner")
local nav = require("./nav")
local quiet = require("./quiet")

local M = {}

type Add = (label: string, icon: string, act: () -> ()) -> ()

-- “Play next”, and “Add to queue” after it, for a song, an episode or a
-- whole album.
function M.queue_lines(add: Add, uri: string)
	add("Play next", "next_up", function()
		B.send("queue_next", { uri = uri })
	end)
	add("Add to queue", "queue", function()
		B.send("queue_add", { uri = uri })
	end)
end

-- Whether a song of the open page can be hidden; nil says no.
function M.hidden(item: B.Row): boolean?
	local page = B.page:peek()
	if page and page.can_hide == true and nav.is_page(nav.current:peek()) then
		return item.hidden == true
	end
	return nil
end

function M.hide_line(add: Add, uri: string, hidden: boolean?)
	if hidden ~= nil then
		add(if hidden then "Unhide this song" else "Hide this song", if hidden then "eye" else "eye-off", function()
			B.send("song_hide", { uri = uri, on = not hidden })
		end)
	end
end

-- The queue as a playlist ----------------------------------------------------

function M.save_queue(): Node
	return ui.show(function()
		return #B.queue:get() > 0
	end, function()
		return quiet {
			id = "save-queue",
			words = "Save as playlist",
			label = "Save the queue as a playlist",
			act = function()
				B.send("queue_save", {})
			end,
		}
	end)
end

-- A playlist's cover ---------------------------------------------------------

-- The picture to show for a playlist: the one just chosen, or its own.
function M.image(uri: string, own: string?): string?
	local new = B.cover:get()
	return if new and new.uri == uri and new.image then new.image else own
end

local PICTURES = { png = true, jpg = true, jpeg = true, heic = true, webp = true, gif = true, tif = true, tiff = true }

-- The cover in a playlist's details: pressed, or with a picture dropped on
-- it, it takes another. `save_cover` sends that one, and `forget_cover`
-- lets go of it when the dialog closes without.
local saved = false

function M.cover(uri: string, own: () -> string?): Node
	saved = false
	local over, landing = ui.use_state(false), ui.use_state(false)
	local function new(): B.NewCover?
		local now = B.cover:get()
		return if now and now.uri == uri then now else nil
	end
	local function choose()
		B.send("cover_choose", { uri = uri })
	end
	local function busy(): boolean
		local now = new()
		return now ~= nil and now.status ~= "ready"
	end
	return ui.column {
		w = 132,
		shrink = 0,
		gap = 8,
		ui.overlay {
			id = "playlist-cover",
			role = "button",
			label = "Change the cover",
			focusable = true,
			focus_on_press = false,
			w = 132,
			h = 132,
			rounded = 8,
			overflow = "hidden",
			on_hover = function(inside)
				over:set(inside)
			end,
			on_click = choose,
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					choose()
					return true
				end
				return nil
			end,
			on_file_hover = function(inside: boolean)
				landing:set(inside)
			end,
			on_file_drop = function(files: any)
				landing:set(false)
				for _, file in files do
					local kind = file.name:lower():match("%.(%w+)$")
					if kind and PICTURES[kind] then
						B.send("cover_choose", { uri = uri, path = file.path })
						return
					end
				end
			end,
			Cover {
				src = function()
					return M.image(uri, own())
				end,
				size = 132,
				rounded = 8,
			},
			ui.show(function()
				return busy() or over:get() or landing:get()
			end, function()
				return ui.column {
					w_full = true,
					h_full = true,
					items = "center",
					justify = "center",
					gap = 6,
					bg = "#00000099",
					color = "#ffffff",
					ui.show(busy, function()
						return Spinner { size = 22 }
					end, function()
						return Icon { "pencil", size = 24 }
					end),
					ui.text {
						function()
							return if busy() then "" elseif landing:get() then "Drop it here" else "Change cover"
						end,
						text_size = "$type.12.5",
						weight = 600,
					},
				}
			end),
		},
		ui.show(function()
			local now = new()
			return now ~= nil and now.error ~= nil
		end, function()
			return ui.text {
				function()
					local now = new()
					return if now then now.error or "" else ""
				end,
				id = "cover-error",
				literal = true,
				role = "alert",
				w_full = true,
				wrap = true,
				text_size = "$type.12",
				line_height = "$line.16",
				color = "$app.danger",
			}
		end),
	}
end

-- Sends the chosen cover, with the rest of a playlist's details.
function M.save_cover(uri: string)
	local now = B.cover:peek()
	if now and now.uri == uri and now.status == "ready" then
		saved = true
		B.send("cover_save")
	end
end

function M.forget_cover()
	local now = B.cover:peek()
	if now and now.status ~= "sending" and not saved then
		saved = true
		B.send("cover_drop")
	end
end

-- The same songs again --------------------------------------------------------

local function said(ask: B.Duplicate): string
	if ask.total == 1 then
		return `“{ask.songs[1] or "This song"}” is in “{ask.name}” already.`
	elseif ask.have >= ask.total then
		return `All {ask.total} songs are in “{ask.name}” already.`
	end
	return `{ask.have} of {ask.total} songs {if ask.have == 1 then "is" else "are"} in “{ask.name}” already.`
end

local function answer(add: string)
	B.send("duplicate_answer", { add = add })
end

-- The question before a playlist takes songs it has.
function M.question(): Node
	return ui.modal {
		open = function()
			return B.duplicate:get() ~= nil
		end,
		on_close = function()
			-- Answered already when a button closed it.
			if B.duplicate:peek() ~= nil then
				answer("none")
			end
		end,
		label = "Already added",
		w = 420,
		p = 20,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = function()
			-- One playlist's question may follow another's.
			return ui.presence(function()
				local ask = B.duplicate:get()
				return if ask then ask.uri else nil
			end, function()
				local ask = B.duplicate:peek() :: B.Duplicate
				local some = ask.have < ask.total
				return ui.column {
					id = "duplicate",
					w_full = true,
					gap = 12,
					ui.text {
						if some then "Some are already added" else "Already added",
						heading = 2,
						text_size = "$type.18",
						weight = 700,
						letter_spacing = -0.2,
					},
					ui.text {
						said(ask),
						literal = true,
						w_full = true,
						wrap = true,
						text_size = "$type.13.5",
						line_height = "$line.20",
						color = "$text.secondary",
					},
					ui.row {
						w_full = true,
						pt = 4,
						gap = 8,
						justify = "end",
						Button {
							id = "duplicate-none",
							label = if some then "Cancel" else "Don’t add",
							on_click = function()
								answer("none")
							end,
						},
						Button {
							id = "duplicate-all",
							label = if some then "Add all" else "Add anyway",
							tone = if some then "quiet" else "primary",
							on_click = function()
								answer("all")
							end,
						},
						if some
							then Button {
								id = "duplicate-new",
								label = "Add only new ones",
								tone = "primary",
								on_click = function()
									answer("new")
								end,
							}
							else nil,
					},
				}
			end, { w_full = true })
		end,
	}
end

return M
