-- What every dialog is made of: the pane, its title, its words, and the
-- buttons along its foot.

local Button = require("../ds/button")
local Icon = require("../ds/icon")
local Spinner = require("../ds/spinner")

local M = {}

export type Props = {
	open: () -> boolean,
	on_close: () -> (),
	label: string,
	w: number?,
	build: () -> Node,
}

function M.view(props: Props): Node
	return ui.modal {
		open = props.open,
		on_close = props.on_close,
		label = props.label,
		w = props.w or 400,
		p = 20,
		rounded = 16,
		bg = "$app.menu",
		border = 1,
		border_color = "$border",
		shadow = "$shadow.lg",
		build = props.build,
	}
end

function M.trim(text: string): string
	return (text:match("^%s*(.-)%s*$") :: any) :: string
end

function M.title(text: string | () -> string): Node
	return ui.text { text :: any, heading = 2, literal = true, w_full = true, wrap = true, text_size = "$type.18", weight = 700, letter_spacing = -0.2 }
end

function M.words(text: string | () -> string): Node
	return ui.text {
		text :: any,
		literal = true,
		w_full = true,
		wrap = true,
		text_size = "$type.13.5",
		line_height = "$line.20",
		color = "$text.secondary",
	}
end

function M.buttons(close: () -> (), yes: Node?, cancel: string?): Node
	return ui.row {
		w_full = true,
		pt = 4,
		gap = 8,
		justify = "end",
		Button { id = "dialog-cancel", label = cancel or "Cancel", on_click = close },
		yes,
	}
end

-- An invitation's link, to read and select. The app copied it as it was made.
function M.link(link: () -> string): Node
	return ui.row {
		w_full = true,
		h = 38,
		px = 12,
		gap = 9,
		items = "center",
		rounded = 9,
		bg = "$app.field",
		border = 1,
		border_color = "$border",
		Icon { "link", size = 15, color = "$text.secondary" },
		ui.text {
			link,
			id = "dialog-link",
			literal = true,
			selectable = true,
			grow = 1,
			basis = 0,
			min_w = 0,
			truncate = true,
			align = "left",
			text_size = "$type.13",
		},
	}
end

-- A button that is busy with what it was pressed for.
function M.busy(words: string): Node
	return ui.row {
		h = 36,
		px = 14,
		gap = 9,
		items = "center",
		role = "status",
		label = words,
		color = "$text.secondary",
		Spinner { size = 14 },
		ui.text { words, text_size = "$type.13", weight = 600 },
	}
end

-- What went wrong, over the buttons.
function M.problem(words: () -> string?): Node
	return ui.show(function()
		local text = words()
		return text ~= nil and text ~= ""
	end, function()
		return ui.row {
			w_full = true,
			gap = 8,
			items = "start",
			live = "polite",
			color = "$app.danger",
			ui.div { pt = 2, Icon { "warning", size = 15 } },
			ui.text {
				function()
					return words() or ""
				end,
				literal = true,
				grow = 1,
				basis = 0,
				min_w = 0,
				wrap = true,
				text_size = "$type.12.5",
				line_height = "$line.18",
			},
		}
	end)
end

return M
