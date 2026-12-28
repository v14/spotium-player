-- Playlists made from words: the field that asks for one, and the words a
-- playlist was made from, to change or to make it again.

local B = require("../bridge")
local Button = require("../ds/button")
local Field = require("../ds/field")
local Icon = require("../ds/icon")
local account = require("./account")
local sheet = require("./sheet")

local M = {}

local asking = ui.state("prompted-open", nil :: ("make" | "edit")?)

local function read(): B.Prompted?
	return B.prompted:get()
end

local function made(uri: string): any
	local prompted = read()
	return if prompted and prompted.open and prompted.open.uri == uri then prompted.open else nil
end

function M.can(): boolean
	return account.can("prompted")
end

function M.make()
	asking:set("make")
	B.send("prompted_shown")
end

local function close()
	asking:set(nil)
end

type Every = "never" | "day" | "week"
local RENEW: { { every: Every, label: string } } = {
	{ every = "never", label = "Never" },
	{ every = "day", label = "Every day" },
	{ every = "week", label = "Every week" },
}

-- A small capsule to press: an idea, or one choice of a few.
local function capsule(props: { id: string, label: string, role: string, checked: (() -> boolean)?, act: () -> (), literal: boolean? }): Node
	local on = props.checked
	return ui.row {
		id = props.id,
		role = props.role :: any,
		label = props.label,
		checked = on,
		focusable = true,
		focus_on_press = false,
		shrink = 0,
		max_w = "100%",
		min_h = 30,
		px = 12,
		py = 5,
		items = "center",
		rounded = 15,
		bg = function()
			return if on and on() then "$app.primary" else "$app.quiet"
		end,
		color = function()
			return if on and on() then "$app.primary.text" else "$text.primary"
		end,
		active = { scale = 0.97 },
		on_click = props.act,
		on_key = function(e)
			if e.key == "Enter" or e.key == " " then
				props.act()
				return true
			end
			return nil
		end,
		ui.text { props.label, literal = true, wrap = true, min_w = 0, text_size = "$type.12.5", line_height = "$line.17", weight = 500 },
	}
end

local Make = ui.component(function(): Node
	local text = ui.use_state("")
	local every = ui.use_state("never" :: Every)
	local function making(): boolean
		local prompted = read()
		return prompted ~= nil and prompted.making
	end
	local function make()
		local words = sheet.trim(text:peek())
		if words ~= "" and not making() then
			B.send("prompted_make", { text = words, every = if every:peek() == "never" then nil else every:peek() })
		end
	end
	-- Its page opens once it is made: nothing is left to ask.
	local was = making()
	ui.effect(function()
		local prompted = read()
		local now = prompted ~= nil and prompted.making
		if was and not now and prompted and not prompted.error then
			close()
		end
		was = now
	end)
	local choices: any = { role = "radiogroup", label = "Make it new", gap = 6, wrap = true, w_full = true }
	for i, one in RENEW do
		choices[i] = capsule {
			id = `prompted-{one.every}`,
			label = one.label,
			role = "radio",
			checked = function()
				return every:get() == one.every
			end,
			act = function()
				every:set(one.every)
			end,
		}
	end
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("Playlist from words"),
		sheet.words("Say what you want to hear: a mood, a moment, artists, a decade."),
		Field { id = "prompted-text", label = "Your words", placeholder = "Warm soul for a rainy Sunday", value = text, lines = 3, autofocus = true },
		ui.show(function()
			local prompted = read()
			return prompted ~= nil and #prompted.ideas > 0 and text:get() == ""
		end, function()
			local ideas = ui.computed(function(): { { id: string, text: string } }
				local prompted = read()
				return if prompted then table.move(prompted.ideas, 1, math.min(#prompted.ideas, 5), 1, {}) else {}
			end)
			return ui.each(ideas, function(idea: { id: string, text: string })
				return capsule {
					id = `idea-{idea.id}`,
					label = idea.text,
					role = "button",
					act = function()
						text:set(idea.text)
					end,
				}
			end, { direction = "row", wrap = true, w_full = true, gap = 6, key = function(idea: { id: string, text: string })
				return idea.id
			end })
		end),
		ui.column {
			w_full = true,
			gap = 7,
			ui.text { "Make it new", text_size = "$type.12", weight = 600, color = "$text.secondary" },
			ui.row(choices),
		},
		sheet.problem(function()
			local prompted = read()
			return if prompted and not prompted.making then prompted.error else nil
		end),
		sheet.buttons(
			close,
			ui.show(making, function()
				return sheet.busy("Finding songs")
			end, function()
				return Button {
					id = "prompted-make",
					label = "Make playlist",
					tone = "primary",
					disabled = function()
						return sheet.trim(text:get()) == ""
					end,
					on_click = make,
				}
			end),
			"Close"
		),
	}
end)

local Edit = ui.component(function(): Node
	local prompted = B.prompted:peek()
	local first: any = if prompted then prompted.open else nil
	local uri = if first then first.uri else ""
	local before: string = if first then first.prompt else ""
	local text = ui.use_state(before)
	local function pending(): boolean
		local now = made(uri)
		return now ~= nil and now.pending
	end
	return ui.column {
		w_full = true,
		gap = 14,
		sheet.title("Made from your words"),
		ui.show(function()
			local now = made(uri)
			return now ~= nil and now.summary ~= nil
		end, function()
			return sheet.words(function()
				local now = made(uri) or first
				return now.summary or ""
			end)
		end),
		Field { id = "prompted-text", label = "Your words", value = text, lines = 3, autofocus = true },
		sheet.problem(function()
			local now = read()
			return if now and not pending() then now.error else nil
		end),
		sheet.buttons(
			close,
			ui.show(pending, function()
				return sheet.busy("Finding songs")
			end, function()
				local function changed(): boolean
					local now = made(uri)
					return now ~= nil and sheet.trim(text:get()) ~= sheet.trim(now.prompt)
				end
				return ui.row {
					gap = 8,
					ui.show(changed, function()
						return Button {
							id = "prompted-save",
							label = "Change songs",
							tone = "primary",
							disabled = function()
								return sheet.trim(text:get()) == ""
							end,
							on_click = function()
								B.send("prompted_edit", { text = sheet.trim(text:peek()) })
							end,
						}
					end, function()
						return Button {
							id = "prompted-refresh",
							label = "Find new songs",
							tone = "primary",
							on_click = function()
								B.send("prompted_refresh")
							end,
						}
					end),
				}
			end),
			"Close"
		),
	}
end)

-- On the page of a playlist the listener made this way.
function M.pill(uri: string): Node
	local function press()
		asking:set("edit")
	end
	return ui.show(function()
		return made(uri) ~= nil
	end, function()
		return ui.row {
			id = "prompt",
			role = "button",
			label = "The words this playlist was made from",
			tooltip = "The words it was made from",
			tooltip_delay = 600,
			focusable = true,
			focus_on_press = false,
			h = 34,
			px = 13,
			gap = 7,
			shrink = 0,
			items = "center",
			rounded = 17,
			border = 1,
			border_color = "$border.strong",
			hover = { bg = "$hover" },
			active = { bg = "$pressed", scale = 0.97 },
			on_click = press,
			on_key = function(e)
				if e.key == "Enter" or e.key == " " then
					press()
					return true
				end
				return nil
			end,
			Icon { "sparkle", size = 14, color = "$text.secondary" },
			ui.text { "Your words", text_size = "$type.13", weight = 600 },
		}
	end)
end

function M.view(): Node
	return ui.div {
		absolute = true,
		w = 0,
		h = 0,
		sheet.view {
			open = function()
				return asking:get() == "make" and M.can()
			end,
			on_close = close,
			label = "Playlist from words",
			w = 460,
			build = function()
				return Make {}
			end,
		},
		sheet.view {
			open = function()
				local prompted = read()
				return asking:get() == "edit" and prompted ~= nil and prompted.open ~= nil
			end,
			on_close = close,
			label = "Made from your words",
			w = 460,
			build = function()
				return Edit {}
			end,
		},
	}
end

return M
