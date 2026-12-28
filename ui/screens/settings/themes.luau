-- Themes: every one there is, to wear, copy, change or remove; and more of
-- them from VS Code, or made here.

local B = require("../../bridge")
local Button = require("../../ds/button")
local Choice = require("../../ds/choice")
local Icon = require("../../ds/icon")
local IconButton = require("../../ds/icon_button")
local Menu = require("../../ds/menu")
local MenuItem = require("../../ds/menu_item")
local Note = require("../../ds/note")
local Preview = require("../../ds/preview")
local Spinner = require("../../ds/spinner")
local ask = require("./ask")
local editor = require("./editor")
local item = require("./item")
local look = require("../../ds/look")
local motion = require("../../ds/motion")
local palettes = require("../../ds/palettes")
local scrollbar = require("../../ds/scrollbar")
local state = require("./state")

local find = ui.state("themes-find", "")
local tab = ui.state("themes-tab", "all")
-- What went wrong before the app was asked.
local trouble = ui.state("themes-trouble", nil :: string?)

-- Bringing themes in ----------------------------------------------------------

local function import(paths: { string })
	trouble:set(nil)
	if #paths > 0 then
		B.send("theme_import", { paths = paths })
	end
end

local function import_file()
	ui.task(function()
		local files = ui.open_files({ title = "Choose a VS Code colour theme", filters = { { "Theme", { "json", "jsonc" } } }, multiple = true }):await()
		local paths = {}
		for i, file in files or {} do
			paths[i] = file.path
		end
		import(paths)
	end)
end

local function import_folder()
	ui.task(function()
		local folder = ui.open_folder({ title = "Choose a VS Code extension’s folder" }):await()
		if folder == nil then
			return
		end
		local ok, file = pcall(function(): any
			return folder:file("package.json"):await()
		end)
		if ok and file then
			import { file.path }
		else
			trouble:set(`“{folder.name}” has no package.json in it, so it is not a VS Code extension.`)
		end
	end)
end

local function import_menu(id: string): Node
	return ui.component(function(): Node
		local open: State<boolean> = ui.use_state(false)
		return Menu.menu {
			open = open,
			label = "Import",
			w = 230,
			anchor = Button {
				id = id,
				label = "Import…",
				on_click = function()
					open:set(not open:peek())
				end,
			},
			lines = function()
				return {
					MenuItem { label = "Theme file…", icon = "import", on_click = import_file },
					MenuItem { label = "VS Code extension’s folder…", icon = "import", on_click = import_folder },
				}
			end,
		}
	end) {}
end

local function new_theme()
	editor.start(look.worn(look.scheme()), true)
end

local function open_folder()
	B.send("themes_folder")
end

-- What came of the last import, and which files can't be read.
local function news(): Node
	local function last(): any
		local themes = B.themes:get()
		return if themes then themes.import else nil
	end
	local function card(id: string, content: any): Node
		content.id = id
		content.live = "polite"
		content.w_full = true
		content.shrink = 0
		content.pl, content.pr, content.py = 14, 8, 10
		content.gap = 10
		content.items = "center"
		content.rounded = 12
		content.bg = "$surface.base"
		content.border = 1
		content.border_color = "$border"
		return ui.row(content)
	end
	local function words(read: () -> string, color: string?): Node
		return ui.text {
			read,
			literal = true,
			hidden = function()
				return read() == ""
			end,
			w_full = true,
			wrap = true,
			align = "left",
			text_size = "$type.12.5",
			line_height = "$line.18",
			color = color or "$text.primary",
		}
	end
	local function problems(list: () -> { B.Broken }): () -> string
		return function()
			local out = {}
			for i, one in list() do
				if i > 6 then
					out[7] = `And {#list() - 6} more.`
					break
				end
				out[i] = `{one.file}: {one.problem}`
			end
			return table.concat(out, "\n")
		end
	end
	return ui.column {
		w_full = true,
		shrink = 0,
		gap = 8,
		hidden = function()
			local themes = B.themes:get()
			return trouble:get() == nil and last() == nil and (themes == nil or #themes.broken == 0)
		end,
		ui.show(function()
			return trouble:get() ~= nil
		end, function()
			return card("themes-trouble", {
				words(function()
					return trouble:get() or ""
				end, "$app.danger"),
				IconButton {
					icon = "close",
					label = "Put this away",
					size = 26,
					glyph = 13,
					on_click = function()
						trouble:set(nil)
					end,
				},
			})
		end),
		ui.show(function()
			return last() ~= nil
		end, function()
			return card("themes-import", {
				ui.show(function()
					local now = last()
					return now ~= nil and now.busy
				end, function()
					return Spinner { size = 16, label = "Reading themes" }
				end),
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					gap = 3,
					words(function()
						local now = last()
						if now == nil then
							return ""
						elseif now.busy then
							return "Reading…"
						elseif #now.added == 0 then
							return if #now.failed == 0 then "There was no theme in it." else ""
						end
						local names = {}
						for i, one in now.added do
							names[i] = one.name
						end
						return `Added {table.concat(names, ", ")}.`
					end),
					words(
						problems(function()
							local now = last()
							return if now then now.failed else {}
						end),
						"$app.danger"
					),
				},
				ui.show(function()
					local now = last()
					return now ~= nil and #now.added == 1
				end, function()
					return Button {
						id = "themes-import-use",
						label = "Use it",
						on_click = function()
							local now = last()
							local theme = if now and now.added[1] then look.find(now.added[1].id) else nil
							if theme then
								state.wear(theme)
								B.send("theme_import_seen")
							end
						end,
					}
				end),
				IconButton {
					id = "themes-import-seen",
					icon = "close",
					label = "Put this away",
					size = 26,
					glyph = 13,
					on_click = function()
						B.send("theme_import_seen")
					end,
				},
			})
		end),
		ui.show(function()
			local themes = B.themes:get()
			return themes ~= nil and #themes.broken > 0
		end, function()
			return card("themes-broken", {
				ui.column {
					grow = 1,
					basis = 0,
					min_w = 0,
					gap = 3,
					words(function()
						local themes = B.themes:get()
						return if themes and #themes.broken == 1 then "One file in the themes folder can’t be used" else "Some files in the themes folder can’t be used"
					end),
					words(
						problems(function()
							local themes = B.themes:get()
							return if themes then themes.broken else {}
						end),
						"$app.danger"
					),
				},
				Button { label = "Show", on_click = open_folder },
			})
		end),
	}
end

-- The list --------------------------------------------------------------------

local ROW = 76

local function used(id: string): string
	local light, dark = look.worn("light").id == id, look.worn("dark").id == id
	return if light and dark then "In use" elseif light then "In use for light" elseif dark then "In use for dark" else ""
end

-- Whether to use it would change anything.
local function worn(theme: palettes.Theme): boolean
	local follow = B.look:get().follow
	return (theme.light == nil or look.worn("light").id == theme.id)
		and (theme.dark == nil or look.worn("dark").id == theme.id)
		and (follow == "system" or (theme :: any)[follow] ~= nil)
end

local function schemes(theme: palettes.Theme): string
	return if theme.dark and theme.light then "Light and dark" elseif theme.dark then "Dark only" else "Light only"
end

local function source(theme: palettes.Theme): string
	return if not theme.own then "Built in" elseif theme.from then `From {theme.from}` else "Yours"
end

local function more(theme: () -> palettes.Theme): Node
	return ui.component(function(): Node
		local open: State<boolean> = ui.use_state(false)
		return Menu.menu {
			open = open,
			label = "More",
			w = 220,
			anchor = IconButton {
				icon = "more",
				label = function()
					return `More for {theme().name}`
				end,
				size = 30,
				on_click = function()
					open:set(not open:peek())
				end,
			},
			lines = function()
				local at = theme()
				local lines: { Node } = {}
				if at.light then
					table.insert(lines, MenuItem {
						label = "Use only for light",
						on_click = function()
							state.wear(at, "light")
						end,
					})
				end
				if at.dark then
					table.insert(lines, MenuItem {
						label = "Use only for dark",
						on_click = function()
							state.wear(at, "dark")
						end,
					})
				end
				table.insert(lines, Menu.line())
				if at.own then
					table.insert(lines, MenuItem {
						label = "Edit",
						on_click = function()
							editor.start(at)
						end,
					})
				end
				table.insert(lines, MenuItem {
					label = "Duplicate and edit",
					on_click = function()
						editor.start(at, true)
					end,
				})
				table.insert(lines, MenuItem {
					label = "Duplicate as a file",
					on_click = function()
						B.send("theme_save", { name = `{at.name} copy`, dark = at.dark, light = at.light, reveal = true })
					end,
				})
				if at.own then
					table.insert(lines, Menu.line())
					table.insert(lines, MenuItem {
						label = "Rename…",
						on_click = function()
							ask.name("Rename the theme", at.name, "Rename", function(name)
								B.send("theme_rename", { id = at.id, name = name })
							end)
						end,
					})
					table.insert(lines, MenuItem {
						label = "Remove…",
						on_click = function()
							ask.sure(
								`Remove “{at.name}”?`,
								if used(at.id) ~= "" then "Its file is deleted, and Spotium’s own theme comes back where it was in use." else "Its file is deleted.",
								"Remove",
								function()
									B.send("theme_remove", { id = at.id })
								end
							)
						end,
					})
				end
				return lines
			end,
		}
	end) {}
end

local function row(first: palettes.Theme, _: State<number>, now: State<any>): Node
	local function theme(): palettes.Theme
		return now:get() or first
	end
	local function on(): string
		return used(first.id)
	end
	return ui.row {
		id = `theme-{first.id}`,
		role = "listitem",
		label = function()
			local at = theme()
			local where = on()
			return `{at.name}, {schemes(at)}, {source(at)}{if where ~= "" then `, {where}` else ""}`
		end,
		w_full = true,
		h = ROW,
		px = 12,
		gap = 14,
		items = "center",
		rounded = 10,
		hover = { bg = "$hover" },
		Preview { light = first.light, dark = first.dark, w = 80, h = 50, rounded = 7 },
		ui.column {
			grow = 1,
			basis = 0,
			min_w = 0,
			gap = 2,
			ui.text {
				function()
					return theme().name
				end,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.13.5",
				line_height = "$line.19",
				weight = 500,
			},
			ui.text {
				function()
					local at = theme()
					return `{schemes(at)} · {source(at)}`
				end,
				literal = true,
				w_full = true,
				truncate = true,
				align = "left",
				text_size = "$type.12",
				line_height = "$line.17",
				color = "$text.secondary",
			},
		},
		ui.text { on, truncate = true, shrink = 0, text_size = "$type.12", weight = 500, color = "$accent" },
		Button {
			label = "Use",
			disabled = function()
				return worn(theme())
			end,
			on_click = function()
				state.wear(theme())
			end,
		},
		more(theme),
	}
end

-- A theme whose colours change is another row, for its preview.
local function key(theme: palettes.Theme): string
	local out = theme.id
	if theme.own then
		for _, scheme in { "dark", "light" } do
			for _, role in palettes.ROLES do
				local palette = (theme :: any)[scheme]
				out ..= if palette then (palette[role] or "-") else "."
			end
		end
	end
	return out
end

local List = ui.component(function(): Node
	local over = ui.use_state(false)
	local found = ui.computed(function(): { palettes.Theme }
		local words, which = find:get():lower():match("^%s*(.-)%s*$") :: string, tab:get()
		local out = {}
		for _, theme in state.themes() do
			local fits = which == "all" or (which == "own") == (theme.own == true)
			if fits and (words == "" or theme.name:lower():find(words, 1, true)) then
				table.insert(out, theme)
			end
		end
		return out
	end)
	return ui.overlay {
		id = "themes",
		w_full = true,
		grow = 1,
		basis = 0,
		min_h = 0,
		on_file_hover = function(inside)
			over:set(inside)
		end,
		on_file_drop = function(files)
			over:set(false)
			local paths = {}
			for i, file in files do
				paths[i] = file.path
			end
			import(paths)
		end,
		ui.column {
			w_full = true,
			h_full = true,
			gap = 14,
			ui.row {
				w_full = true,
				gap = 10,
				shrink = 0,
				items = "center",
				flex_wrap = true,
				ui.row {
					grow = 1,
					basis = 150,
					min_w = 130,
					h = 32,
					px = 10,
					gap = 8,
					items = "center",
					rounded = 9,
					bg = "$app.field",
					Icon { "search", size = 15, color = "$text.secondary" },
					ui.input {
						id = "themes-find",
						label = "Find a theme",
						placeholder = "Find a theme",
						inputmode = "search",
						value = find,
						grow = 1,
						basis = 0,
						min_w = 0,
						h = 30,
						p = 0,
						border = 0,
						bg = "transparent",
						focus = { border = 0, shadow = false, outline = 0 },
						text_size = "$type.13",
						on_key = function(e)
							if e.key == "Escape" and find:peek() ~= "" then
								find:set("")
								return true
							end
							return nil
						end,
					},
				},
				Choice {
					id = "themes-tab",
					label = "Which themes",
					options = { { id = "all", label = "All" }, { id = "built-in", label = "Built in" }, { id = "own", label = "Yours" } },
					value = function()
						return tab:get()
					end,
					pick = function(id)
						tab:set(tostring(id))
					end,
				},
			},
			ui.row {
				w_full = true,
				gap = 8,
				shrink = 0,
				flex_wrap = true,
				Button { id = "theme-new", label = "New theme", on_click = new_theme },
				import_menu("theme-import"),
				Button { id = "themes-folder", label = "Open themes folder", on_click = open_folder },
			},
			news(),
			ui.div {
				w_full = true,
				grow = 1,
				basis = 0,
				min_h = 0,
				mx = -12,
				ui.show(
					function()
						return #found:get() == 0
					end,
					function()
						return Note {
							id = "themes-none",
							icon = "swatch",
							title = function()
								return if find:get():find("%S") then "No theme by that name" else "No themes of your own yet"
							end,
							text = function()
								return if find:get():find("%S") then "Try another name." else "Make one with New theme, or drop a VS Code colour theme here."
							end,
						}
					end,
					function()
						return ui.list {
							id = "themes-list",
							role = "list",
							label = "Themes",
							w = "100%",
							h = "100%",
							data = found,
							key = key,
							row = row,
							height = ROW,
							scrollbar = scrollbar(),
							overscroll = "contain",
						}
					end
				),
			},
		},
		ui.column {
			absolute = true,
			left = -8,
			right = -8,
			top = -8,
			bottom = 12,
			gap = 8,
			items = "center",
			justify = "center",
			rounded = 14,
			border = 2,
			border_color = "$accent",
			bg = "$app.menu",
			pointer_events = "none",
			aria_hidden = true,
			opacity = ui.tween(over, { from = 0, to = 0.94, duration = motion.FAST }),
			Icon { "import", size = 30, color = "$accent" },
			ui.text { "Drop a colour theme, or an extension’s folder", text_size = "$type.15", weight = 600 },
		},
	}
end)

local function body(): Node
	return ui.presence(
		function()
			return if editor.editing:get() then "edit" else "list"
		end,
		function(what)
			return if what == "edit" then editor.view() else List {}
		end,
		{ w_full = true, grow = 1, basis = 0, min_h = 0, enter = motion.fade_in(motion.FAST), exit = motion.fade(0, 1) }
	)
end

local function done(act: () -> ()): () -> ()
	return function()
		state.go("themes")
		act()
	end
end

return {
	id = "themes",
	title = "Themes",
	icon = "swatch",
	body = body,
	-- For the field that finds a setting: these are drawn there.
	sections = {
		{
			rows = {
				{
					title = "All themes",
					text = "Every theme there is, to use, copy, rename or remove.",
					words = "colours colors browse search built in yours rename remove delete",
					control = function()
						return Button { label = "Open", on_click = done(function() end) }
					end,
				},
				{
					title = "New theme",
					text = "Made here, from the one in use.",
					words = "create make edit custom palette colours colors",
					control = function()
						return Button { label = "New theme", on_click = done(new_theme) }
					end,
				},
				{
					title = "Import a theme",
					text = "A VS Code colour theme, or an extension’s folder.",
					words = "vs code vscode json extension",
					control = function()
						return import_menu("theme-import-found")
					end,
				},
				{
					title = "Themes folder",
					text = "Your own themes are small files in it. Changes show at once.",
					words = "files json finder open",
					control = function()
						return Button { label = "Open", on_click = open_folder }
					end,
				},
			},
		},
	},
} :: item.Page
