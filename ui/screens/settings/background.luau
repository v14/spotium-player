-- The background's part of Settings (docs/bridge/background.md): which
-- picture, what lies over it, and where it shows. A picture may also be
-- dropped anywhere on it.

local B = require("../../bridge")
local Button = require("../../ds/button")
local Choice = require("../../ds/choice")
local Setting = require("../../ds/setting")
local Slider = require("../../ds/slider")
local Spinner = require("../../ds/spinner")
local adjust = require("./background_adjust")
local backdrop = require("../backdrop")
local background = require("../../ds/background")
local effects = require("../../ds/background_effects")
local motion = require("../../ds/motion")

local M = {}

local KINDS = { "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff" }

local function now(): B.Background?
	return B.background:get()
end

local function kind(): string
	local at = now()
	return if at then at.kind else "none"
end

local function picture(): any
	local at = now()
	return if at then at.picture else nil
end

local function keeping(): boolean
	local at = now()
	return at ~= nil and at.keeping
end

local function set(changes: { [string]: any })
	B.send("background_set", changes)
end

local function choose()
	ui.task(function()
		local files = ui.open_files({ title = "Choose an image", filters = { { "Images", KINDS } } }):await()
		if files and files[1] then
			B.send("background_keep", { path = files[1].path })
		end
	end)
end

-- The picture as it will be, small: with its place, and with the effect if
-- there is one.
local function preview(w: number, h: number, effect: () -> string): Node
	return ui.overlay {
		w_full = true,
		max_w = w,
		h = h,
		shrink = 0,
		rounded = 6,
		overflow = "hidden",
		bg = "$app.well",
		border = 1,
		border_over = true,
		border_color = "$border",
		pointer_events = "none",
		background.Layer {
			look = function()
				local look = backdrop.look()
				if not look then
					return nil
				end
				local small = table.clone(look)
				small.effect = effect()
				-- As soft for its size as the window's.
				small.blur = (look.blur or 0) * w / 1200
				return small
			end,
			bare = true,
		},
	}
end

local function picture_row(): Node
	return Setting.row {
		id = "background-picture",
		title = "Your image",
		text = function()
			local own = picture()
			if own and own.problem then
				return nil
			end
			return if own
				then `{own.width} × {own.height}. Spotium keeps its own copy.`
				else "Choose one, or drop it here."
		end,
		problem = function()
			local own = picture()
			return if own then own.problem else nil
		end,
		hidden = function()
			return kind() ~= "image" and not keeping()
		end,
		lead = ui.show(function()
			local own = picture()
			return kind() == "image" and own ~= nil and own.src ~= nil
		end, function()
			return preview(72, 46, function()
				return "none"
			end)
		end),
		control = ui.row {
			gap = 8,
			items = "center",
			shrink = 0,
			ui.show(keeping, function()
				return ui.row {
					role = "status",
					gap = 8,
					px = 6,
					items = "center",
					color = "$text.secondary",
					Spinner { size = 14 },
					ui.text { "Adding…", text_size = "$type.13" },
				}
			end),
			ui.show(function()
				local own = picture()
				return own ~= nil and own.src ~= nil and not keeping()
			end, function()
				return Button { id = "background-adjust", label = "Adjust", on_click = adjust.open }
			end),
			ui.show(function()
				return picture() ~= nil
			end, function()
				return Button { id = "background-choose", label = "Replace", on_click = choose }
			end, function()
				return Button { id = "background-choose", label = "Choose…", tone = "primary", on_click = choose }
			end),
			ui.show(function()
				return picture() ~= nil
			end, function()
				return Button {
					id = "background-remove",
					label = "Remove",
					on_click = function()
						B.send("background_remove")
					end,
				}
			end),
		},
	}
end

local function off(): boolean
	return kind() == "none"
end

local function tile(effect: effects.Effect): Node
	local function chosen(): boolean
		local at = now()
		return at ~= nil and effects.get(at.effect).id == effect.id
	end
	return ui.column {
		id = `background-effect-{effect.id}`,
		role = "radio",
		label = effect.name,
		description = effect.about,
		checked = chosen,
		p = 8,
		gap = 8,
		rounded = 10,
		border = 1,
		border_color = function()
			return if chosen() then "$text.primary" else "transparent"
		end,
		bg = function()
			return if chosen() then "$app.selected" else "$app.field"
		end,
		hover = { bg = "$app.field.hover" },
		focus_on_press = false,
		on_click = function()
			set { effect = effect.id }
		end,
		preview(112, 64, function()
			return effect.id
		end),
		ui.column {
			w_full = true,
			gap = 1,
			ui.text { effect.name, w_full = true, align = "left", text_size = "$type.13", weight = 500 },
			ui.text {
				effect.about,
				w_full = true,
				wrap = true,
				align = "left",
				text_size = "$type.12",
				line_height = "$line.16",
				color = "$text.secondary",
			},
		},
	}
end

local function effect_row(): Node
	local tiles: any = {
		id = "background-effects",
		role = "radiogroup",
		label = "Effect",
		w_full = true,
		grid = true,
		cols = "repeat(auto-fit, minmax(96, 1fr))",
		gap = 8,
		focusable = true,
		focus_on_press = false,
		on_key = function(e)
			local by = if e.key == "ArrowLeft" or e.key == "ArrowUp"
				then -1
				elseif e.key == "ArrowRight" or e.key == "ArrowDown" then 1
				else 0
			local at = B.background:peek()
			if by == 0 or not at then
				return nil
			end
			local i = table.find(effects.list, effects.get(at.effect)) or 1
			local to = effects.list[math.clamp(i + by, 1, #effects.list)]
			if to.id ~= at.effect then
				set { effect = to.id }
			end
			return true
		end,
	}
	for i, effect in effects.list do
		tiles[i] = tile(effect)
	end
	return Setting.row { title = "Effect", hidden = off, below = ui.row(tiles) }
end

local Amount = ui.component(function(props: { field: "dim" | "blur", title: string, text: string }): Node
	local field = props.field
	local function value(): number
		local at: any = now()
		return if at then at[field] else 0
	end
	local at = ui.use_state(value())
	local held = ui.use_state(false)
	ui.effect(function()
		local to = value()
		if not held:peek() then
			at:set(to)
		end
	end)
	local function percent(): string
		return `{math.round(at:get() * 100)}%`
	end
	return Setting.row {
		title = props.title,
		text = props.text,
		hidden = off,
		control = ui.row {
			gap = 12,
			items = "center",
			shrink = 0,
			Slider {
				id = `background-{field}`,
				label = props.title,
				w = 180,
				at = at,
				held = held,
				value = value,
				value_text = percent,
				on_drag = function(to)
					at:set(to)
					set { [field] = to }
				end,
			},
			ui.text { percent, w = 38, align = "right", text_size = "$type.12.5", color = "$text.secondary" },
		},
	}
end)

local Section = ui.component(function(): Node
	local over = ui.use_state(false)
	return ui.overlay {
		id = "background-settings",
		w_full = true,
		shrink = 0,
		on_file_hover = function(inside)
			over:set(inside)
		end,
		on_file_drop = function(files)
			over:set(false)
			if files[1] then
				B.send("background_keep", { path = files[1].path })
			end
		end,
		Setting.section {
			title = "Background",
			Setting.row {
				title = "Behind Spotium",
				text = function()
					local at = kind()
					return if at == "image"
						then "An image of your own."
						elseif at == "playing" then "The cover of the song that plays, softened."
						else "Nothing but glass."
				end,
				problem = function()
					local at = now()
					return if at then at.error else nil
				end,
				control = Choice {
					id = "background-kind",
					label = "Background",
					options = {
						{ id = "none", label = "None" },
						{ id = "image", label = "Image" },
						{ id = "playing", label = "Now playing" },
					},
					value = kind,
					pick = function(id)
						set { kind = id }
					end,
				},
			},
			picture_row(),
			effect_row(),
			Amount { field = "dim", title = "Dim", text = "Text stays readable at any setting." },
			Amount { field = "blur", title = "Blur", text = "Softens the image." },
			Setting.row {
				title = "Where it shows",
				hidden = off,
				control = Choice {
					id = "background-where",
					label = "Where it shows",
					options = { { id = "window", label = "Behind the whole window" }, { id = "home", label = "Home only" } },
					value = function()
						local at = now()
						return if at then at.where else "window"
					end,
					pick = function(id)
						set { where = id }
					end,
				},
			},
		},
		-- While a file is held over it.
		ui.row {
			absolute = true,
			left = 0,
			top = 0,
			w_full = true,
			h_full = true,
			items = "center",
			justify = "center",
			rounded = 12,
			border = 2,
			border_color = "$accent",
			bg = "$app.menu",
			pointer_events = "none",
			aria_hidden = true,
			opacity = ui.tween(over, { from = 0, to = 0.92, duration = motion.FAST }),
			ui.text { "Drop it to use it as the background", text_size = "$type.15", weight = 600 },
		},
		adjust.view(),
	}
end)

-- Nothing in an app that has no backgrounds.
function M.Section(): Node
	return ui.show(function()
		return B.background:get() ~= nil
	end, function()
		return Section {}
	end)
end

return M
