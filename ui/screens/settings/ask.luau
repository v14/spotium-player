-- What Settings asks before it does something: a name, or whether one is sure.

local Button = require("../../ds/button")
local Field = require("../../ds/field")

local M = {}

type Ask = {
	title: string,
	text: string?,
	button: string,
	-- Given when it asks for a name: what stands in the field at first.
	name: string?,
	danger: boolean?,
}

local ask = ui.state("settings-ask", nil :: Ask?)

-- What to do on a yes. (A state holds no functions.)
local run: ((name: string) -> ())? = nil

function M.name(title: string, name: string, button: string, yes: (name: string) -> ())
	run = yes
	ask:set { title = title, name = name, button = button }
end

function M.sure(title: string, text: string, button: string, yes: () -> ())
	run = yes :: any
	ask:set { title = title, text = text, button = button, danger = true }
end

local function close()
	ask:set(nil)
end

local Pane = ui.component(function(props: { ask: Ask }): Node
	local of = props.ask
	local name = ui.use_state(of.name or "")
	local function done()
		local words = (name:peek():match("^%s*(.-)%s*$") :: any) :: string
		if of.name and words == "" then
			return
		end
		close()
		if run then
			run(words)
		end
	end
	return ui.column {
		w_full = true,
		gap = 14,
		ui.text { of.title, literal = true, heading = 2, wrap = true, text_size = "$type.18", weight = 700, letter_spacing = -0.2 },
		if of.text
			then ui.text { of.text, literal = true, w_full = true, wrap = true, align = "left", text_size = "$type.13.5", line_height = "$line.20", color = "$text.secondary" }
			else nil,
		if of.name then Field { id = "ask-name", label = "Name", value = name, autofocus = true, on_submit = done } else nil,
		ui.row {
			w_full = true,
			pt = 4,
			gap = 8,
			justify = "end",
			Button { id = "ask-cancel", label = "Cancel", on_click = close },
			Button {
				id = "ask-yes",
				label = of.button,
				tone = if of.danger then "danger" else "primary",
				on_click = done,
				disabled = if of.name
					then function()
						return not name:get():find("%S")
					end
					else nil,
			},
		},
	}
end)

function M.view(): Node
	return ui.modal {
		open = ui.computed(function()
			return ask:get() ~= nil
		end),
		on_close = close,
		label = function()
			local now = ask:get()
			return if now then now.title else ""
		end,
		w = 400,
		p = 22,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = function()
			local now = ask:peek()
			return if now then Pane { ask = now } else ui.div {}
		end,
	}
end

return M
