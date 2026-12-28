-- What a page of Settings is made of. Each says its rows as data, so that
-- the field over the list can find any of them and draw it where it is found.

local Setting = require("../../ds/setting")

local M = {}

export type Row = {
	title: string,
	text: (string | () -> string?)?,
	problem: (() -> string?)?,
	-- Other words one may look for it with.
	words: string?,
	hidden: (() -> boolean)?,
	control: (() -> Node)?,
	below: (() -> Node)?,
	id: string?,
}

export type Section = {
	title: string?,
	text: string?,
	id: string?,
	hidden: (() -> boolean)?,
	rows: { Row }?,
	-- In place of rows: a section that draws itself. It is found by its
	-- title and its words, and then says where it is.
	node: (() -> Node)?,
	words: string?,
}

export type Page = {
	id: string,
	title: string,
	icon: string,
	-- Whether there is anything to set there now.
	there: (() -> boolean)?,
	sections: { Section },
	-- In place of the scrolling column of sections.
	body: (() -> Node)?,
}

function M.row(row: Row): Node
	return Setting.row {
		id = row.id,
		title = row.title,
		text = row.text,
		problem = row.problem,
		hidden = row.hidden,
		control = if row.control then row.control() else nil,
		below = if row.below then row.below() else nil,
	}
end

function M.section(section: Section): Node
	if section.node then
		return ui.column { id = section.id, w_full = true, hidden = section.hidden, section.node() }
	end
	local props: any = { title = section.title, text = section.text, id = section.id }
	for i, row in section.rows or {} do
		props[i] = M.row(row)
	end
	return ui.column { w_full = true, hidden = section.hidden, Setting.section(props) }
end

return M
