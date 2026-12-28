-- Making a theme: its few colours, worn by the whole window while one sets
-- them, and which of them Spotium moved so that they can be read.

local B = require("../../bridge")
local Button = require("../../ds/button")
local Choice = require("../../ds/choice")
local ColorField = require("../../ds/color_field")
local Field = require("../../ds/field")
local Icon = require("../../ds/icon")
local derive = require("../../ds/derive")
local look = require("../../ds/look")
local palettes = require("../../ds/palettes")
local scrollbar = require("../../ds/scrollbar")

local M = {}

type Scheme = derive.Scheme

export type Editing = {
	-- Of the theme that is changed, nil for a new one.
	id: string?,
	name: string,
	dark: palettes.Palette?,
	light: palettes.Palette?,
	scheme: Scheme,
}

-- Kept when Settings are closed in the middle of it; what is worn is not.
M.editing = ui.state("theme-editing", nil :: Editing?)

-- A theme of the listener's own is changed, any other one copied.
function M.start(theme: palettes.Theme, copy: boolean?)
	local scheme = look.scheme()
	if (theme :: any)[scheme] == nil then
		scheme = if theme.dark then "dark" else "light"
	end
	M.editing:set {
		id = if theme.own and not copy then theme.id else nil,
		name = if theme.own and not copy then theme.name else `{theme.name} copy`,
		dark = if theme.dark then table.clone(theme.dark) else nil,
		light = if theme.light then table.clone(theme.light) else nil,
		scheme = scheme,
	}
end

local ROLES: { { role: string, label: string, text: string, must: boolean? } } = {
	{ role = "background", label = "Background", text = "What the songs lie on", must = true },
	{ role = "text", label = "Text", text = "Titles, and most of what one reads", must = true },
	{ role = "accent", label = "Accent", text = "What is playing, links and what is chosen", must = true },
	{ role = "muted", label = "Quiet text", text = "Artists, and words beside a title" },
	{ role = "faint", label = "Faint text", text = "Times, numbers and hints" },
	{ role = "raised", label = "Raised", text = "What is chosen, and lies on the panels" },
	{ role = "card", label = "Panels", text = "The library, Now Playing, the player" },
	{ role = "shell", label = "Window", text = "Behind the panels" },
	{ role = "danger", label = "Warnings", text = "What went wrong, and what deletes" },
}
local LABEL: { [string]: string } = {}
for _, of in ROLES do
	LABEL[of.role] = of.label
end

local function change(changes: { [string]: any })
	local now = M.editing:peek()
	if now then
		local to: any = table.clone(now)
		for name, value in changes do
			to[name] = value
		end
		M.editing:set(to)
	end
end

local function palette(now: Editing): palettes.Palette
	return (now :: any)[now.scheme]
end

local function put(role: string, color: string?)
	local now = M.editing:peek()
	if now then
		local to: any = table.clone(palette(now))
		to[role] = color
		change { [now.scheme] = to }
	end
end

local function box(rows: any): Node
	rows.w_full = true
	rows.mt = -1
	return ui.div {
		w_full = true,
		shrink = 0,
		rounded = 12,
		overflow = "hidden",
		bg = "$surface.base",
		border = 1,
		border_over = true,
		border_color = "$border.subtle",
		ui.column(rows),
	}
end

local Pane = ui.component(function(): Node
	local first = M.editing:peek() :: Editing
	local name = ui.use_state(first.name)
	local lit = ui.use_state("")
	local saving = ui.use_state(false)
	-- What it was while it goes.
	local last = first
	local function now(): Editing
		last = M.editing:get() or last
		return last
	end
	local values = ui.computed(function(): { [string]: string }
		local at = now()
		return derive.palette(palette(at), at.scheme)
	end)
	local changed = ui.computed(function(): { derive.Changed }
		local at = now()
		return derive.look(palette(at), at.scheme).changed
	end)

	ui.effect(function()
		local at = now()
		look.draft:set { scheme = at.scheme, palette = palette(at) }
	end)
	ui.on_cleanup(function()
		look.draft:set(nil)
	end)
	ui.effect(function()
		change { name = name:get() }
	end)

	local function leave()
		M.editing:set(nil)
	end
	local before = B.themes:peek()
	local stamp = if before and before.saved then before.saved.stamp else nil
	-- Worn until the app has it, so that the old theme does not show between.
	ui.effect(function()
		local themes = B.themes:get()
		if saving:peek() and themes and themes.saved and themes.saved.stamp ~= stamp then
			leave()
		end
	end)
	local function save()
		local at = M.editing:peek()
		local words = name:peek():match("^%s*(.-)%s*$") :: string
		if at == nil or words == "" or saving:peek() then
			return
		end
		saving:set(true)
		local themes = B.themes:peek()
		stamp = if themes and themes.saved then themes.saved.stamp else nil
		B.send("theme_save", { id = at.id, name = words, dark = at.dark, light = at.light, wear = if at.id then nil else "both" })
		-- It said why it could not, and the colours are still here.
		ui.after(3000, function()
			saving:set(false)
		end)
	end

	local function other(): Scheme
		return if now().scheme == "dark" then "light" else "dark"
	end
	local function both(): boolean
		local at = now()
		return at.dark ~= nil and at.light ~= nil
	end

	-- A theme has one set of colours or both.
	local function drop()
		local at = now()
		local left: any = table.clone(at)
		left.scheme = other()
		left[at.scheme] = nil
		M.editing:set(left)
	end
	local function add()
		local to = other()
		change { scheme = to, [to] = table.clone((palettes.DEFAULT :: any)[to]) }
	end
	local function half(label: string, two: boolean, scheme: Scheme, act: () -> ()): Node
		return ui.show(function()
			return both() == two and now().scheme == scheme
		end, function()
			return Button { id = if two then "theme-scheme-remove" else "theme-scheme-add", label = label, on_click = act }
		end)
	end

	local fields: any = { id = "theme-colours" }
	for i, of in ROLES do
		fields[i] = ColorField {
			id = `colour-{of.role}`,
			label = of.label,
			text = of.text,
			value = function()
				return values:get()[of.role]
			end,
			set = function(color)
				put(of.role, color)
			end,
			auto = if of.must
				then nil
				else function()
					return (palette(now()) :: any)[of.role] == nil
				end,
			reset = if of.must
				then nil
				else function()
					put(of.role, nil)
				end,
			open = function()
				return lit:get() == of.role
			end,
			toggle = function()
				lit:set(if lit:peek() == of.role then "" else of.role)
			end,
		}
	end

	return ui.column {
		id = "theme-editor",
		w_full = true,
		grow = 1,
		basis = 0,
		min_h = 0,
		ui.scroll {
			w_full = true,
			grow = 1,
			basis = 0,
			min_h = 0,
			scrollbar = scrollbar(),
			overscroll = "contain",
			ui.column {
				w_full = true,
				gap = 18,
				pb = 20,
				Field { id = "theme-name", label = "Name", value = name, on_submit = save },
				ui.row {
					w_full = true,
					gap = 10,
					items = "center",
					flex_wrap = true,
					ui.show(both, function()
						return Choice {
							id = "theme-scheme",
							label = "Which of its two sets of colours",
							options = { { id = "dark", label = "Dark" }, { id = "light", label = "Light" } },
							value = function()
								return now().scheme
							end,
							pick = function(scheme)
								change { scheme = scheme }
							end,
						}
					end, function()
						return ui.text {
							function()
								return if now().scheme == "dark" then "Its dark colours" else "Its light colours"
							end,
							text_size = "$type.14",
							weight = 600,
						}
					end),
					ui.div { grow = 1 },
					half("Remove dark", true, "dark", drop),
					half("Remove light", true, "light", drop),
					half("Add light", false, "dark", add),
					half("Add dark", false, "light", add),
				},
				ui.show(function()
					return #changed:get() > 0
				end, function()
					return ui.column {
						id = "theme-changed",
						live = "polite",
						w_full = true,
						p = 14,
						gap = 10,
						rounded = 12,
						bg = "$surface.base",
						border = 1,
						border_color = "$border",
						ui.text {
							"Changed so that they can be read",
							w_full = true,
							align = "left",
							text_size = "$type.13",
							weight = 600,
						},
						ui.each(changed, function(one: derive.Changed)
							return ui.row {
								w_full = true,
								gap = 8,
								items = "center",
								ui.text { LABEL[one.role] or one.role, grow = 1, basis = 0, min_w = 0, truncate = true, align = "left", text_size = "$type.12.5", color = "$text.secondary" },
								ui.div { w = 16, h = 16, rounded = 5, bg = one.from, border = 1, border_over = true, border_color = "$border.strong" },
								Icon { "chevron", size = 12, color = "$text.tertiary" },
								ui.div { w = 16, h = 16, rounded = 5, bg = one.to, border = 1, border_over = true, border_color = "$border.strong" },
								ui.text { one.to, w = 62, align = "right", font = "mono", text_size = "$type.12", color = "$text.secondary" },
							}
						end, {
							key = function(one: derive.Changed)
								return one.role .. one.from .. one.to
							end,
							w_full = true,
							gap = 6,
						}),
					}
				end),
				box(fields),
			},
		},
		ui.row {
			w_full = true,
			shrink = 0,
			py = 16,
			gap = 8,
			justify = "end",
			border = 1,
			border_sides = { 1, 0, 0, 0 },
			border_color = "$border.subtle",
			Button { id = "theme-cancel", label = "Cancel", on_click = leave },
			Button {
				id = "theme-save",
				label = "Save",
				tone = "primary",
				disabled = function()
					return saving:get() or not name:get():find("%S")
				end,
				on_click = save,
			},
		},
	}
end)

function M.view(): Node
	return Pane {}
end

return M
