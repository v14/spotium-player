-- How every page of Settings is laid out: a titled group, and rows in it
-- with the words on the left and what one sets on the right.

local M = {}

export type Section = {
	title: string?,
	-- A word about the whole group, under its title.
	text: string?,
	id: string?,
	[number]: Node?,
}

function M.section(props: Section): Node
	local rows: any = {
		w_full = true,
		-- The first row's line hides above the edge.
		mt = -1,
	}
	for i = 1, 40 do
		if props[i] then
			table.insert(rows, props[i])
		end
	end
	return ui.column {
		id = props.id,
		role = "group",
		label = props.title,
		w_full = true,
		shrink = 0,
		gap = 8,
		if props.title
			then ui.text { props.title, heading = 2, align = "left", text_size = "$type.14", line_height = "$line.20", weight = 600 }
			else nil,
		if props.text
			then ui.text {
				props.text,
				w_full = true,
				mt = -4,
				mb = 2,
				wrap = true,
				align = "left",
				text_size = "$type.12.5",
				line_height = "$line.18",
				color = "$text.secondary",
			}
			else nil,
		ui.div {
			w_full = true,
			rounded = 12,
			overflow = "hidden",
			bg = "$surface.base",
			border = 1,
			border_over = true,
			border_color = "$border.subtle",
			ui.column(rows),
		},
	}
end

export type Row = {
	title: string,
	-- What it does, in a line or two. nil from a function is nothing.
	text: (string | () -> string?)?,
	-- What went wrong with it.
	problem: (() -> string?)?,
	-- What one sets it with.
	control: Node?,
	-- Under the words, as wide as the row.
	below: Node?,
	-- A small picture before the words.
	lead: Node?,
	id: string?,
	hidden: (() -> boolean)?,
}

local function words(read: () -> string?, color: any): Node
	return ui.text {
		function()
			return read() or ""
		end,
		hidden = function()
			return (read() or "") == ""
		end,
		w_full = true,
		wrap = true,
		align = "left",
		text_size = "$type.12.5",
		line_height = "$line.18",
		color = color,
	}
end

function M.row(props: Row): Node
	local text = props.text
	return ui.column {
		id = props.id,
		hidden = props.hidden,
		w_full = true,
		px = 16,
		py = 12,
		gap = 12,
		border = 1,
		border_sides = { 1, 0, 0, 0 },
		border_color = "$border.subtle",
		ui.row {
			w_full = true,
			min_h = 32,
			gap = 20,
			items = "center",
			props.lead,
			ui.column {
				grow = 1,
				basis = 0,
				min_w = 0,
				gap = 2,
				ui.text { props.title, literal = true, w_full = true, wrap = true, align = "left", text_size = "$type.13.5", line_height = "$line.19", weight = 500 },
				if type(text) == "function"
					then words(text, "$text.secondary")
					elseif text then words(function()
						return text
					end, "$text.secondary")
					else nil,
				if props.problem then words(props.problem, "$app.danger") else nil,
			},
			props.control,
		},
		props.below,
	}
end

return M
