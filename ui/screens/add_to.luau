-- “Add to playlist” in a menu, with one's own playlists beside it. The field
-- on top finds one. It stays put while the list under it scrolls.

local B = require("../bridge")
local Icon = require("../ds/icon")
local Menu = require("../ds/menu")
local MenuItem = require("../ds/menu_item")
local dialogs = require("./dialogs")
local mine = require("./mine")
local picker = require("./picker")
local scrollbar = require("../ds/scrollbar")
local songs = require("./songs")

-- What stands over the list, with the pane's own edge: the field, two lines
-- and what sets them apart.
local ROW, TOP = 30, 118
-- How many lines stand over the list.
local FIXED = 2

type Props = { uris: { string }, except: string?, close: () -> (), ready: State<number> }

local Pane = ui.component(function(props: Props): Node
	local uris = props.uris
	local words = ui.use_state("")
	-- The line the keys are at: the fixed ones first, then the list.
	local at = ui.use_state(1)
	-- Whether to show it: not before a key is used.
	local keys = ui.use_state(false)
	local found = ui.computed(function(): { B.Playlist }
		B.playlists:get()
		local text = words:get():lower()
		local out = {}
		for _, item in mine.playlists() do
			if item.uri ~= props.except and (text == "" or item.name:lower():find(text, 1, true)) then
				table.insert(out, item)
			end
		end
		return out
	end)
	local field, list = ui.ref(), ui.ref()
	-- The lines that are built, by what they are.
	local built: { [string]: Element } = {}

	local function name(i: number): string?
		if i == 1 then
			return "new"
		elseif i == 2 then
			return "choose"
		end
		local item = found:peek()[i - FIXED]
		return if item then item.uri else nil
	end
	local function move(to: number)
		at:set(math.clamp(to, 1, FIXED + #found:peek()))
		local rows = list:peek()
		if rows and at:peek() > FIXED then
			rows:scroll_to_row(at:peek() - FIXED, { align = "nearest" })
		end
	end
	local function lit(id: string): () -> boolean
		return function()
			found:get()
			return keys:get() and name(at:get()) == id
		end
	end
	local function over()
		keys:set(false)
	end
	ui.effect(function()
		local text = words:get()
		keys:set(text ~= "")
		move(if text ~= "" and #found:peek() > 0 then FIXED + 1 else 1)
	end)
	-- Chosen as a press chooses it, so that the menus close as they do then.
	local function choose()
		local id = name(at:peek())
		local line = if id then built[id] else nil
		if line and line.mounted and line:focus() then
			ui.after(0, function()
				for _, control in ui.controls() do
					if control.focused and control.role == "menuitem" then
						ui.press(control.handle)
						return
					end
				end
			end)
		end
	end
	local function take()
		local input = field:peek()
		if input then
			input:focus()
		end
	end
	ui.effect(function()
		if props.ready:get() > 0 then
			ui.after(0, take)
		end
	end)

	local function line(id: string, label: string, icon: string, act: () -> ()): Node
		return MenuItem {
			label = label,
			icon = icon,
			lit = lit(id),
			on_over = over,
			on_mount = function(element)
				built[id] = element
			end,
			on_click = act,
		}
	end

	-- With the pointer here, typing finds a playlist.
	return Menu.frame({
		ui.row {
			w_full = true,
			h = 32,
			px = 9,
			gap = 8,
			mb = 5,
			items = "center",
			rounded = 8,
			bg = "$app.field",
			Icon { "search", size = 14, color = "$text.secondary" },
			ui.input {
				id = "add-find",
				ref = field,
				label = "Find a playlist",
				placeholder = "Find a playlist",
				value = words,
				grow = 1,
				min_w = 0,
				h = 30,
				p = 0,
				border = 0,
				bg = "transparent",
				focus = { border = 0, shadow = false, outline = 0 },
				text_size = "$type.13",
				on_key = function(e)
					if e.key == "ArrowDown" or e.key == "ArrowUp" then
						if keys:peek() then
							move(at:peek() + (if e.key == "ArrowDown" then 1 else -1))
						else
							keys:set(true)
							move(1)
						end
					elseif e.key == "PageDown" or e.key == "PageUp" then
						keys:set(true)
						move(at:peek() + (if e.key == "PageDown" then 8 else -8))
					elseif e.key == "Enter" then
						if keys:peek() then
							choose()
						end
					elseif e.key == "ArrowLeft" and words:peek() == "" then
						props.close()
					else
						return nil
					end
					return true
				end,
			},
		},
		line("new", "New playlist", "plus", function()
			dialogs.create(uris)
		end),
		line("choose", "Choose playlists…", "check-circle", function()
			picker.open { uris = uris }
		end),
		ui.show(
			function()
				return #found:get() > 0
			end,
			function()
				return ui.column {
					w_full = true,
					Menu.line(),
					ui.list {
						id = "add-list",
						ref = list,
						w_full = true,
						h = function()
							return math.min(#found:get() * ROW, Menu.room(420, TOP))
						end,
						data = found,
						key = "uri",
						height = ROW,
						scrollbar = scrollbar(),
						overscroll = "contain",
						row = function(item: B.Playlist): Node
							return MenuItem {
								label = item.name,
								literal = true,
								lit = lit(item.uri),
								on_over = over,
								on_mount = function(element)
									built[item.uri] = element
								end,
								ticked = function()
									return songs.held(item.uri) >= #uris
								end,
								tick = "Already added",
								on_click = function()
									B.send("playlist_add", { uri = item.uri, uris = uris })
								end,
							}
						end,
					} :: any,
				}
			end,
			function()
				return ui.show(function()
					return words:get() ~= ""
				end, function()
					return ui.text {
						"Nothing by that name",
						w_full = true,
						align = "center",
						py = 14,
						text_size = "$type.13",
						color = "$text.secondary",
					}
				end)
			end
		),
	}, take)
end)

-- `except` is the playlist the songs are in already.
return function(uris: { string }, except: string?): Node
	local stop: (() -> ())? = nil
	return Menu.beside {
		label = "Add to playlist",
		icon = "add-circle",
		w = 256,
		shown = function(on)
			if on then
				stop = songs.look { uris = uris }
			elseif stop then
				stop()
				stop = nil
			end
		end,
		pane = function(close, ready)
			return Pane { uris = uris, except = except, close = close, ready = ready }
		end,
	}
end
